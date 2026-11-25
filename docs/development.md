# Development

How to build, run, test and examine Brickloft. It is a Rust workspace of two
crates and needs only [Rust](https://rustup.rs).

## Run it

```sh
cargo run --release -p brickloft-editor        # the editor (the program is called `brickloft`)
cargo run --release -p brickloft-editor -- 4   # the same, opening on the fifth form in the menu
```

Without `--release` it builds faster and the editor still runs well: the
fitting crate and all dependencies are optimised even in a debug build (see
`[profile.dev]` in `Cargo.toml`). Recording a GIF is the exception. Its
work is the editor's own code, which a debug build leaves unoptimised, so a
recording asked for at 20 pictures a second keeps about 11 and holds each
frame it takes one in for some 70 ms. Record with `--release`.

The program writes nothing beside where it was started. Each kind of file
has one place, the same on Windows, macOS and Linux
([editor/src/places.rs](../editor/src/places.rs)):

| File | Written by | Where |
|---|---|---|
| `<folder>/<name>.brz` | Saved forms, one prefab for each save | `Documents/brickloft/forms/` in the home folder |
| `brickloft-N.png` | Save screenshot, F12 | `Pictures/brickloft/` in the home folder |
| `brickloft-<date>-<time>.gif` | Record GIF, F11 | the same pictures folder |
| `brickloft-report-N.txt` | Save report | `brickloft/` in the system's temporary folder |
| `brickloft-build.brz` | Ctrl+C: the prefab put on the clipboard | the same temporary folder |
| `<name>.brdb` | Save as World, and MCP's `save_world`: a Brickadia world | the game's worlds folder, `%LOCALAPPDATA%\Brickadia\Saved\Worlds`; if that is not there, `Documents/brickloft/worlds/` in the home folder; `BRICKLOFT_WORLDS` names another. Under `cargo test`, a folder in the system's temporary folder, never the game's |
| `brickloft-crash.txt` | A crash: what went wrong and where ([editor/src/crash.rs](../editor/src/crash.rs)) | the same temporary folder |

The temporary folder is `%TEMP%` on Windows, `$TMPDIR` on macOS and `/tmp`
on Linux unless `TMPDIR` says otherwise. The commands below take a report's
path, which **Save report** shows when it writes one.

The optional browser page is built with `sh build-editor.sh`; see
[web-page.md](web-page.md).

## Run it hidden, for tests

An agent that runs the editor to test a change starts it hidden, so that
no window opens on the user's screen (the user, 2026-11-18):

```sh
cargo run --release -p brickloft-editor -- --claude --hidden --port 0
```

The program takes these words after its name. `brickloft --help` lists
them, and a word it does not know stops it with that list, so a mistyped
`--hidden` cannot open a window by mistake.

| Word | What it does |
|---|---|
| a number | Opens on that form of the menu, counted from 0. |
| `--claude` | Listens for MCP from the start, as ticking **Let Claude drive the editor** does ([mcp.md](mcp.md)). |
| `--port N` | Listens on port N in place of 7878; port 0 takes any free port. The environment variable `BRICKLOFT_MCP_PORT` gives a port too, and `--port` overrides it. |
| `--hidden` | Shows no window and puts nothing in the taskbar; the editor is driven over MCP alone. It implies `--claude`, and listens on a free port unless a port is given, so it never takes the port of the user's own editor. |
| `--size WxH` | Draws at W by H pixels: a hidden editor's frame, 1280x800 unless given, or the inside of a window, which otherwise opens maximised. |
| `--most-plant-bricks N` | The most bricks Randomize may give a landscape's plants, in place of the hard maximum of 4 million (`memory::HARD_MOST`: past it the plants take minutes to build and slow every frame). The editor otherwise takes the least of that, a quarter of the computer's memory at about 400 bytes a brick and half the graphics card's at about 64 (`editor/src/memory.rs`); the shares still hold when N is given. It sets the panel's **Most plant bricks** for that run, in place of the value kept from an earlier one, which may be anything (`memory::at_start`). A landscape held to it says so under Randomize and as `plants_held_because`. |
| `--generator-port N` | Speaks to the picture generator on loopback port N in place of 7879, and starts it there when Generate or Install is pressed ([generator.md](generator.md)), so that a test's editor never reaches the generator of the editor the user has open. |
| `--rest-in-background` | Turns on the panel's **Rest in the background** for that run, in place of the value kept: while the window is not the one in use it draws nothing, waking fifteen times a second to answer MCP and take in builds (`editor/src/rest.rs`). A hidden editor rests only when given this word, drawing just the pictures asked of it, and never because of the value kept on the computer, so an agent's editor draws as it always has unless asked. |
| `--renderer gl` or `--renderer vulkan` | Draws with OpenGL or with Vulkan, to test one. Unless given, the editor draws with Vulkan where the card offers it (a Vulkan 1.3 device; mesh shaders are used where present) and with OpenGL otherwise, or where Vulkan will not open; a line in the panel says which draws the view and why. The Vulkan renderer draws everything OpenGL does, in a window or hidden ([plan/rendering.md](plan/rendering.md), branch B); `render::VULKAN_DEFAULT` makes it the default, as the user asked on 2026-11-21. A browser page always draws with OpenGL (WebGL). With `--renderer vulkan` the line says "Drawn with Vulkan" and the card. `BRICKLOFT_TEST_RENDERER=vulkan` runs `editor/tests/hidden.rs` with `--renderer vulkan`. For trying the window's paths in a hidden editor: `BRICKLOFT_VULKAN_SWAPCHAIN=1` shows each frame on the hidden window through a swapchain as well, and `BRICKLOFT_VULKAN_SAMPLES=4` draws four samples a pixel as a window does. `BRICKLOFT_VULKAN_MESH=0` draws every brick from its look's mesh where the card has mesh shaders. |

Environment variables the editor and its tests read. Each is optional, and
every one is listed here (a test, `every_launch_option_and_variable_is_documented`
in `core/tests/layout.rs`, fails when one is read and not listed):

| Variable | What it does |
|---|---|
| `BRICKLOFT_MCP_PORT` | The port MCP listens on, as `--port` gives it; `--port` overrides it. |
| `BRICKLOFT_WORLDS` | A folder for Save as World and `save_world` to write worlds to, in place of the game's own worlds folder: for a game installed elsewhere, or macOS and Linux, where the editor does not know the game's folder. Made if it is not there. |
| `BRICKLOFT_FRAME_TIMES` | A file to write each frame's timings to: the stages of a frame on the processor and the card's own time ([performance.md](performance.md), step 0), and last (`thread_ms`, Windows) the window thread's own processor time in the frame, which other programs' load does not lengthen. Unset, timing costs nothing. |
| `BRICKLOFT_FRAME_TIMES_UNPACED` | With timing on, draws frames as fast as the card can, without waiting for the display, so that a hidden editor's frames can be timed flat out. |
| `BRICKLOFT_FACE_BITS` | Which faces of a brick are worked out as hidden and left out of drawing ([plan/rendering.md](plan/rendering.md), visible-face bits). `0` or `1`; its default is given there and in `editor/src/shown.rs`. For measuring what the bits save. |
| `BRICKLOFT_TEST_RENDERER` | `gl` or `vulkan`: the renderer `editor/tests/hidden.rs` asks the hidden editor for. |
| `BRICKLOFT_VULKAN_SWAPCHAIN` | `1` shows a hidden editor's frames on its window through a swapchain as well, to try the window's path without a window that can be seen. |
| `BRICKLOFT_VULKAN_SAMPLES` | `4` draws four samples a pixel in a hidden editor, as a window does. |
| `BRICKLOFT_VULKAN_MESH` | `0` draws every brick from its look's mesh, without mesh shaders, where the card has them, to compare the two paths. |
| `BRICKLOFT_PRINT_MCP` | Set while running the MCP tests, prints the MCP text of a test's landscape, to read what an agent is told. |
| `BRICKLOFT_WRITE_DOCS` | Set while running `the_docs_hold_every_setting_of_every_table`, writes the settings rows of [mcp.md](mcp.md) from the tables instead of checking them. |
| `BRICKLOFT_LAWN` | For the measurement of a large landscape's plants (`timing_the_plants_of_a_large_landscape`, in the editor's `measure_editor` example; see [Measure it](#measure-it)): half the lawn's width in microbricks, 500 (a lawn 1000 by 800) unless given. |
| `BRICKLOFT_CEILING` | For `timing_the_plants_of_a_large_landscape`: the most bricks its plants may be, in place of `memory::HARD_MOST`. |
| `BRICKLOFT_ALONE` | Set for `timing_the_plants_of_a_large_landscape`: each plant is also built alone on one thread, for what that sums to, the slowest few, and the time by stage. |

Once listening, the editor prints the port it took on its standard output,
in one line: `brickloft mcp port 51234`. Connect to
`http://127.0.0.1:51234/mcp`, and call the `quit` tool when done
([mcp.md](mcp.md#for-automated-testing)). On Windows, start it from a
shell that reads its output; PowerShell's `Start-Process` gives it a
console window of its own unless told `-NoNewWindow`.

A hidden editor still has a window, since OpenGL is reached through one,
but winit makes it without the flag that puts it on the screen. Each frame
is drawn in a colour texture and a depth texture of the `--size`, and
`take_screenshot`, `start_gif` and the screenshot code read from them.
The pixels of a window that is not on the screen are left undefined by
OpenGL, and some drivers do not keep them, so the window itself would give
blank screenshots ([editor/src/window.rs](../editor/src/window.rs),
`Canvas`). The frame loop is the same one a window runs, paced at sixty
frames a second by the clock, because no screen paces it.

To check from PowerShell that nothing is shown, list the process's
top-level windows with `IsWindowVisible`: the window titled Brickloft is
hidden. `Get-Process brickloft | Select MainWindowHandle` is not a test of
it. Every winit program on Windows has one more window, a transparent
16-pixel tool window that receives winit's own messages, which is marked
visible but is never drawn and never in the taskbar, and
`MainWindowHandle` names that window.

What differs in a hidden editor:

- The panel is laid out at one pixel to a point, whatever the screen's
  scaling, so its pictures are alike on every computer.
- Edges are not smoothed. The window's surface is multisampled; the
  texture is not.
- No key or click of the person at the desk reaches it. F12 (screenshot),
  F11 (GIF), Ctrl+C and the panel's buttons cannot be used; `take_screenshot`,
  `start_gif` and `stop_gif` can, and MCP's `pointer` presses the mouse and
  a few keys (the rotation keys among them) for a test.
- A GIF it saves is not put on the clipboard, which belongs to the person
  at the desk.
- It closes on `quit`, or by itself after 20 minutes with no MCP request.
- If it cannot have its port, it says why on its standard error and stops
  with exit code 1.

[editor/tests/hidden.rs](../editor/tests/hidden.rs) runs the program this
way on every `cargo test`: it reads the port, asks for a screenshot,
checks its size and that it is not blank, and quits it. Its other tests
drive the editor as the player or an agent does, and compare pictures by
their pixels: bricks dragged from the bar, glass, a camera inside a block,
and 200 forms drawn where they stand (more than a row of OpenGL's table
of forms).

## Test it

```sh
cargo test          # everything: about 230 tests, under a minute
cargo test -p brickloft-core
cargo test -p brickloft-editor
```

What the tests hold the code to:

- **Shapes:** every pose of every brick has the right volume and corners,
  and every pose can be reached by one of the game's 24 orientations.
- **Fitters:** no two bricks hold the same point; every form builds bricks
  the game can place; spheres, rings and arches come out mirror symmetric; a
  pyramid is exactly its four slopes; named forms stay under a stated share
  of stepped faces.
- **Measurement:** a lone brick of each shape has the surface area of its
  solid, and the discrepancy the fitter reports is the real disagreement.
- **Editor:** dragging, undo, grids, picking, copy and paste, tested through
  the same functions the mouse and keys call, with no window.
- **Prefabs and worlds:** written and read back with the `brdb` crate,
  every brick the same and in the same place; no chunk of any grid over
  the most the game reads (`brz::MOST_IN_A_CHUNK`), tried at a small
  limit and at the game's own with over a million bricks in one chunk. A
  prefab of several grids, made in memory as the game makes one, is pasted
  and copied back with every brick of every grid the same
  (`brz::bricks_by_grid` reads each grid's bricks by where the grid
  stands), and a build the editor cut onto extra grids pastes back as its
  forms; through the workspace, a pasted group is set down, dragged and
  undone as one (`state/tests/group.rs`).

A fix for a bug comes with a test that fails when the bug is put back.

Every test runs and passes; none is marked `#[ignore]` (the user,
2026-11-21: "A test that is 'not meant to pass' doesn't make sense").
`core/tests/layout.rs` fails on an `#[ignore]` in any test. So:

- A measurement, which prints figures and checks nothing, is not a
  test: it is a named measurement in its crate's example, `measure_core` or
  `measure_editor` ([Measure it](#measure-it)).
- Numbers pinned in a test (the digests in `core/tests/pinned.rs`,
  `pinned_furniture.rs`, `same_shape.rs`, the lawn prints) are taken
  anew from the test itself: when they change, its failure names what
  changed and prints the numbers as they now are, to paste in. A change
  that moves them on purpose says why in its commit.
- Figures that a check works out anyway are printed by it, to be read
  with `-- --nocapture` (each seam of a join in
  `a_seam_is_no_rougher_than_it_was_measured_to_be`, the forms at both
  reaches in `core/tests/reach.rs`, the largest lawn's keeping).
- The clipboard tests (`editor/src/send.rs`) take the system's
  clipboard, one at a time, and put back what was on it when they end,
  passed or failed. Windows' clipboard history may still list what they
  copied.

The timing tests hold a build's processor time to a bound and not its
time on the clock: `par::meter` (test builds only: core's own, and the
editor's by core's `meter` feature, which only its dev-dependency
switches on) adds up the
processor time of every thread a build shares its work out to. A thread
waiting for a core is not counted, and neither is which thread did a
piece of the work, so a machine busy with other tests or another build
leaves the figure as it was and the tests pass under load. Each bound is
about two and a half times what it measured alone, so a build ten times
slower fails.

Each thread's time is asked of the system:

- Windows on x86-64: the thread's cycles (`par::thread_cycles`,
  `QueryThreadCycleTime`), counted in the processor's time-stamp
  counter, and turned into time at the counter's rate
  (`par::cycles_a_nanosecond`, measured once a run against the clock).
  They are exact to the thread's switching, so a test may time work of
  a fraction of a millisecond. The frame times' `thread_ms` is the same
  count.
- Windows elsewhere: `GetThreadTimes`, which counts in ticks of 15.6
  ms, so a test of short work there times many goes of it together.
- Linux: `/proc/thread-self/schedstat`; elsewhere, the clock.

What the meter cannot leave out is a busy machine's effect on the work
itself (a core shared with a second thread, the cache and memory all the
cores share), so a test that must be tight takes the least of a few runs
(`meter::least`).

## Measure it

Each crate has a measuring example, `measure_core` and `measure_editor`
(two names, since examples of one name in two crates would be written
to the same file): named measurements of what a build
or a change costs, printed and checking nothing. With no name it lists
them. Run them with `--release`, which the figures in
[performance.md](performance.md) were taken with.

```sh
cargo run --release -p brickloft-core --example measure_core                     # the list
cargo run --release -p brickloft-core --example measure_core -- where_the_time_goes
cargo run --release -p brickloft-core --example measure_core -- landscapes_to_look_at lands/
cargo run --release -p brickloft-editor --example measure_editor -- timing_a_touch_on_lawns_of_three_sizes
BRICKLOFT_LAWN=300 cargo run --release -p brickloft-editor --example measure_editor -- timing_the_plants_of_a_large_landscape
```

| Crate | Measurements |
|---|---|
| core | `how_long_a_bookcase_takes`, `how_many_bricks_each_kind_is`, `how_long_the_large_pieces_take` (furniture); `how_long_glazing_takes`, `how_much_frame` (glass); `how_long_a_lawn_takes`, `where_a_touch_on_a_lawn_goes`, `landscapes_to_look_at <folder>` (lawns); `how_long_a_bloom_takes`, `where_the_time_goes` (plants); `spawn_cost` (threads) |
| editor | `how_long_the_bits_take`, `how_long_taking_a_lawn_is`, `timing_sculpting_a_lawn`, `timing_a_touch_on_lawns_of_three_sizes`, `timing_a_cube_on_a_lawn`, `timing_the_plants_of_a_large_landscape` |

Each was a test marked `#[ignore]` of the same name until 2026-11-21.
The examples `timing`, `large` and `progress` in `core/examples` time
representative forms, the step 0 forms and the progress bar.

## Examine a fit

A saved report can be rebuilt and measured again from the command line,
which is how a change to a fitter is judged.

```sh
# rebuild the form in a report and print a fresh report
cargo run --release -p brickloft-core --example inspect -- brickloft-report-1.txt

# the same form with settings changed
cargo run --release -p brickloft-core --example inspect -- brickloft-report-1.txt thick=4 depth=3

# just the brick count, extent and discrepancy
cargo run --release -p brickloft-core --example extent -- brickloft-report-1.txt

# draw the form's bricks as a picture, seen from 250 degrees round and 30 up
cargo run --release -p brickloft-editor --example form_picture -- brickloft-report-1.txt fit.png 250 30

# take a prefab of poles, round and octagonal bricks through the editor and back,
# checking each is written as it was read, and draw them (or `every`, `row`)
cargo run --release -p brickloft-editor --example special_bricks -- in.brz out.brz bricks.png

# draw two forms joined: a cube, and a ball 12 along x and 18 up with a blend of 2,
# the whole of both (zoom 0), with the bricks the join changed drawn darker
cargo run --release -p brickloft-editor --example join_picture -- join.png 250 30 0 0 0 0 cube.txt@0,0,0 ball.txt@12,0,18@blend=2 zone

# time a set of representative forms
cargo run --release -p brickloft-core --example timing

# time the form in a report, measured and unmeasured, optionally scaled up
cargo run --release -p brickloft-core --example timing -- brickloft-report-1.txt 3
```

A report has these sections:

| Section | What it holds |
|---|---|
| `[spec]` | the form's settings, one `key = value` a line; this alone is enough to rebuild it |
| `[fit]` | brick counts by kind, the form's volume, the discrepancy |
| `[improvable]`, `[worst]` | the cells where bricks and form disagree most |
| `[surface]` | the share of the outside within 10, 20, 30 and 45 degrees of the true surface, the stepped share, the same by layer, the worst faces |
| `[section ...]` | cuts through bricks and form together, drawn in text |

In a section drawing, `#` is brick and form, `O` is brick outside the form,
`!` is form with no brick, and `.` is neither.

`core/src/report.rs` documents the format. The `[spec]` section is a form's save text, written and read by `core/src/report/text.rs`.

## Layout of the code

The full map, with checklists of what a change touches, is
[plan/code-map.md](plan/code-map.md); the rules for adding code are
[plan/extending.md](plan/extending.md).

```
core/src/
  curves.rs       curves, flattened to polylines
  sdf.rs          solids as distance functions
  shapes.rs       the nine brick shapes as corner masks
  orient.rs       corner mask -> the game's asset, orientation and size
  spec.rs         a form's settings -> the right fitter -> bricks: Spec and build
  spec/           form.rs (what each form is), solid.rs (the solid a form is), fitters.rs (which fitter,
                  and the fit), faces.rs (patterns on a form's faces), grown.rs (plant and lawn models), tests.rs
  spec/cube.rs    the cube: a box with its sides on the lattice
  spec/error.rs   BuildError, why a form could not be built
  fit_volume.rs   cell by cell
  fit_planar.rs   flat outlines
  fit_round.rs    spheres, ellipsoids, domes
  fit_pyramid.rs  pyramids
  fit_stack.rs    round tubes as pipes
  fit_lathe.rs    profiles spun about an axis
  fit_ribbon.rs   bands and tubes lifted out of their plane
  pattern.rs      the tile patterns laid on a form; pattern/ settings.rs (the Mosaic's table), stones.rs,
                  drawn.rs (bricks, cobblestone, planks), figured.rs (medallions, the rug), tests.rs
  tree.rs         plants: the kinds (PLANTS, a row each) and their trunks
  tree/           settings.rs (the table), model.rs (the solids, Grown, Model), pine.rs, palm.rs, broadleaf.rs,
                  garden.rs (bushes and flowers), lay.rs (along a line), and a file per family; tests.rs
  furniture.rs    furniture: a bookcase laid out board by board, with its books; the kinds and their settings
  furniture/      settings.rs (the table), kinds.rs (what a seed picks, each kind's own settings), parts.rs (legs,
                  tops, backs), tables.rs, seating.rs,
                  storage.rs, lights.rs, bed.rs, pots.rs, trellis.rs, pictures.rs
  maze.rs         mazes: the cells, the walls taken out, the way through
  maze/walls.rs   a maze's bricks: fitted walls, textures, hedge, floor
  blend.rs        joined forms fitted as one solid where they meet
  par.rs          sharing work out over threads
  report.rs       measuring a fit; the report format
  settings.rs     the settings! macro: a form's settings as one table (grass/settings.rs is the Landscape's)
  report/         a form's save text: text.rs (spec_text and parse_spec), fields.rs (each comma setting
                  listed once, for writing, reading and naming), error.rs (ReadError, what reading can fail with)
  surface.rs      the surface survey and section drawings
editor/src/
  lib.rs          the frame loop: events, fit, draw
  state.rs        the workspace; state/ menu.rs (the menu, each form's start), a file per form's own work and per concern (see plan/code-map.md)
  panel.rs        the settings panel and its shared helpers; panel/ a file per form's controls
  help.json       the explanation shown for each control not in a settings table, by name
  camera.rs       the flown camera
  brz.rs          the prefab file, and the clipboard; a chunk of more bricks than the game reads (MOST_IN_A_CHUNK, 1,000,000) has the rest put on grids of their own; brz/pasted.rs a prefab made elsewhere read, every grid of it, as Bricks forms in one group
  world.rs        Save as World: the prefab's bricks as a world (.brdb) in the game's worlds folder
  mesh.rs         a triangle mesh for each brick shape
  material.rs     the bricks' shader, with edge lines
  mcp.rs          the listener Claude drives the editor through (see mcp.md); mcp/tools.rs what each tool does
  mcp_tools.json  the tools it offers: names, descriptions and schemas
  paint.rs        colouring a form
  ruler.rs        the rulers
  turn_cube.rs    the cube R held chooses a face of (state/turning.rs: the rotation keys)
  eyedropper.rs   the pipette beside each colour: what asks for a colour and what gives one meet there
  store.rs        saved forms
  send.rs         saving a report and a screenshot; a picture, text or a file put on the clipboard
  gif.rs          recording the window as an animated GIF; gif/tests.rs its tests, with a reader of GIFs
  places.rs       where each kind of file is kept
  settings.rs     settings kept on this computer (the tooltip switch, the most cells in one form, the most plant bricks, the longest GIF recording as `longest_recording` in minutes), in a file of name = value lines
  crash.rs        writing a crash to brickloft-crash.txt
  icon.rs         the window's icon
```

`core` depends on nothing but a vector-maths crate and knows nothing of the
game's file format or the window. Everything it does can be run and tested
from the command line.

## Dependencies

| Crate | Used by | Why this and not by hand |
|---|---|---|
| `glam` (f64 only) | core | vector maths |
| `three-d` (window and panel features only) | editor | rendering, picking and the panel in one crate |
| `brdb` (its `brz` and `brdb` features), desktop only | editor | the game's own prefab and world formats; the alternative is re-deriving their schemas from the game with no way to check the result. A world is an SQLite database, so the `brdb` feature builds SQLite from C (`rusqlite` with `bundled`, through `libsqlite3-sys`). Measured 2026-11-22 on the user's desktop: about 23 seconds more for a clean release build (`libsqlite3-sys` 19 s and its build script 4 s, `rusqlite` 3 s; once, then cached) and 1.6 MB more in the release program. An incremental build is not changed. The browser page has no `brdb`, so no SQLite |
| `clipboard-win` | editor, Windows | putting a file on the clipboard; the alternative is the raw Win32 calls it wraps |
| `wasm-bindgen`, `web-sys`, `js-sys` | editor, browser page only | the bridge between the compiled program and the page |

Not used: a game engine (several times the compile time and download for
the same needs), or any async runtime.

## Conventions

- Comments say why a thing is done the way it is, and what was tried
  before, not what the line does.
- Where a method was replaced, the comment keeps the reason and the
  measurement that decided it.
- Long lines are deliberate; the code is not run through `cargo fmt`.
- What a kind of thing is, apart from the code that builds it, is one row
  of one table and not a `match` per fact: a plant kind is a row of
  `tree::PLANTS` (its save word, category, starting numbers, size, salt,
  trunk and how it is grown), a form's facts are `spec::Form::facts`, and a
  save line's comma values are one `values` list in `report/fields.rs`. A
  new kind or form is then a row, and the compiler or a test names what
  is missing. A plant's salt is fixed per kind and never its place in the
  table, so adding a kind changes no other kind's plants.
- Failures are an enum per feature with one `Display` (`mesh::MeshError`,
  `report::ReadError`, `spec::BuildError`), so that code and tests tell
  failures apart by variant and never by the words of a message.
