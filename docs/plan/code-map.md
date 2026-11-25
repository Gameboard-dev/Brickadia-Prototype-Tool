# Code map

For an agent starting cold: what each module is for, and the files a
common change touches. Search for a name before reading a long file, and
read long files by the ranges a search gives. The rules for adding code
are in [extending.md](extending.md).

## core (no window, no game file format; everything testable from the command line)

| Module | What it is |
|---|---|
| `spec.rs` | `Spec`, a form's settings, and `build` and its passes: brick size (the finest that fits, `finest_that_fits`), mirrors, symmetry, settling |
| `spec/` | `form.rs` what each form is (`Form`, `FORMS`, `Form::facts`); `solid.rs` the solid a form is (`Solid`, `Probe`, its curve, mirror, a hedge's or a strip's band); `fitters.rs` which fitter a solid goes to, and the fit; `faces.rs` tile patterns on a form's flat faces and a box's sides; `grown.rs` the Plant's and the Landscape's models from a spec (and the kinds of a landscape's added points: terrain, river points, ponds and their shore points); `water_points.rs` moving a river's or a pond's point and keeping a river joined to its pond; `cube.rs` the cube; `legs.rs` an arch's legs; `error.rs` `BuildError`; `tests.rs` |
| `settings.rs` | the `settings!` macro: a form's settings as one table (whole numbers, decimals, ticks, seeds, words, pairs) and `Field`, what the editor needs of each |
| `report/` | the save format: `text.rs` (`spec_text`, `parse_spec`), `fields.rs` (each comma setting's values in order), `error.rs` (`ReadError`) |
| `report.rs` | measuring a fit, and the report |
| `curves.rs`, `sdf.rs`, `shapes.rs`, `orient.rs` | curves, solids as distance functions, the brick shapes, a shape to the game's asset |
| `fit_*.rs` | the fitters: cell by cell, flat outlines (its tests in `fit_planar/tests.rs`), round, pyramid, stacked, lathe; `fit_volume/join.rs` joins alike neighbouring bricks of every fitted build into one, and ramps that run on, the last pass of `spec::build_at`; where ramps met (`Built::seams`) for the paint (`editor/src/paint.rs`, `Paint::run_on`) |
| `occupied.rs` | the room a brick list fills, cell by cell and exactly (`cells`, `digest`): the proof that a change which only cuts the same room into other bricks moved nothing (`core/tests/same_shape.rs`) |
| `blend.rs`, `blend/` | joined forms fitted as one where they meet |
| `grass.rs` | the Landscape: the lawn laid out by rule, water, cliffs, the brush |
| `grass/` | `settings.rs` its settings table (and, with `maze/settings.rs`, the pattern for every form's); `water.rs` the water (streams and falls between ponds, where water stands and drains, `spill`, and its bricks, `pooled`); `blades.rs` the blades, stones and reeds laid tile by tile (`Rule`); `land.rs` Randomize (`land/layout.rs` its composition: fall, river, ponds); `terrain.rs` its terrain; `noise.rs` the landscape's one set of noises (value, gradient, fBm, ridged, warp, meander); `profile.rs` its height profiles (a touch's bell, a pond's outline, the edge's smooth minimum); `river.rs` a river's bed from its control points; `plated.rs` the plated style; `style.rs` styles; `kept.rs` what is kept between builds |
| `tree.rs`, `tree/` | the Plant form: `PLANTS`, a row per kind; its settings table (`settings`); the solids it is the union of and the fitted `Model` (`model`, with `Model::cell_bits`, a surface cell's samples a cell at a time for `fit_volume_with`); how the pine, the palms and the broadleaf trees grow (`pine`, `palm`, `broadleaf`), the bushes and flowers (`garden`), a plant along a line (`lay`); a file per family (`fungus`, `jungle`, `succulent`, `bloom`, `potted`, `vine`, `small`, `over`) |
| `furniture.rs`, `furniture/` | furniture: the kinds; its settings table (`settings`); what a seed picks and each kind's own settings (`kinds`); a file per family |
| `maze.rs`, `maze/` | the Maze form; `maze/settings.rs` its settings table, `maze/walls.rs` its walls |
| `pillar.rs`, `pillar/` | the Pillar form; `pillar/settings.rs` its settings table |
| `glass.rs`, `glass/` | glazing: `settings.rs` its table; `forms.rs` how each form is glazed (box, greenhouse, windows), and `face_picture`, the picture a stained face is drawn from; `rotunda.rs` a dome, a vault and a round greenhouse (`Dome`); `stained.rs` stained glass, a picture's interface and its drawing; `cathedral.rs` the Cathedral subject, its grammar, plan by size and drawing, and `cathedral/arch.rs` an arch's recursive tracery and the lancets' `Slot`s a picture may fill, and the arch's rose over lancets; `tracery.rs` the compass-and-ruler shapes it is drawn with; `flower.rs` the original rose flower (Subject Rose); `grisaille.rs` grisaille; `palette.rs` the period palettes; `hue.rs` what each piece's colour follows, kept with a build (`Built::tints`) so that a change of Period or Colours recolours its bricks (`Built::recoloured`) and fits none; `cut.rs` the real-glass cut of a picture into pieces; `front.rs` a built window seen straight on, to measure its lead and stone against its sketch; `tiling.rs` a dome's windows; `forms::Tinted` a face drawn cell by cell from a Canvas's picture |
| `canvas.rs`, `canvas/` | the Canvas, a picture laid on a form's flat faces (the Texture list's Canvas): where it is offered (`offered`, `laid`), the glass layout it is laid by (`glass`, `glazed`), its alpha by Transparency (`alpha`), its fallbacks (`settle`), the size note (`picture_notice`); `settings.rs` its table (Detail, Transparency, One picture per face, Style, Shapes, Block size); `faces.rs` the faces with a canvas and their panes (`faces`, `across`, `panes`, `INSET`), and each face's picture (`picture_of`); `picture.rs` the picture: its `Source`, where it lies on the face (`place`, `view`), the size check (`least_across`, run behind the window by `least_behind`), the generator's prompt (`full_prompt`), `paint`, and the Pixels style (`pixelated`, centred blocks by `block_start`); `pixels.rs` linear light, Oklab, area means, SSIM; `geometrize.rs` geometrize-lib translated (MIT, see THIRD-PARTY.md): a picture fitted with flat-colour shapes, opaque ones scored a row at a time (`Sums`), and the Canvas's own thin bars (`Shape::Bar`); `patches.rs` the Geometrize style: shapes per face area (`shapes_for`), each patch's colour as the picture shows over it (`shown`), the fit's shapes as exact regions, laid on the cells as patches and cut by `snap::patches`; `tests.rs` |
| `rotunda.rs`, `rotunda/` | a sphere drawn out past round, Stretch or Vault (`Plan`: its round part and straight lengths, which `sdf`, `fit_round` and the glass share), and the glazed circle deep enough to be a round greenhouse (`round_house`) with its roof; `settings.rs` its table |
| `curved.rs`, `curved/` | a curved wall of bricks or cobbles in straight segments, each on a grid of its own turned to the wall (`Turned`, kept in `Built::turned`): the cuts by curvature (`plan`), the pieces kept whole at a joint (`Sheet`), the laying (`lay`); a band laid so is chosen in `spec/walled.rs`, a theta maze's walls in `maze/walls.rs` (`Walls::turned`). The editor draws each part as a set after the forms' own (`turned.rs`), and writes each as a grid of its own (`brz::prefab_with`) |
| `pattern.rs`, `pattern/` | the Texture patterns: `settings.rs` the Mosaic's table; `stones.rs` stepping stones; `drawn.rs` the patterns drawn by rule (bricks, cobblestone, planks); `figured.rs` the medallions and the rug |
| `mesh.rs`, `mesh/` | imported meshes |
| `bricks.rs`, `studded.rs`, `plates.rs`, `special.rs` | game bricks placed one by one, studded bricks, composed plates, poles and round bricks |
| `par.rs`, `progress.rs` | work over threads, progress and cancelling; `par::meter`, the processor time of every thread a build uses, for the timing tests; `par::thread_cycles`, a thread's own processor time in counter units, which the meter and the frame times both read |
| `volume.rs`, `volume/` | a solid sampled into sparse chunks of 16 cells and rebuilt only where it changes (`Volume`), and the strokes that add to it or cut it (`Stroke`, `stroked`, `ground`): for the caves |

## editor

| Module | What it is |
|---|---|
| `lib.rs` | the frame loop: events, building, drawing, the MCP calls of the frame |
| `state.rs` | `State`, the workspace, and what every form shares: picking, adding, painting, loading a spec |
| `state/` | `menu.rs` the forms of the menu (`Menu`) and each form's start (`usual_*`, `preset`); a form's own work: `landscape.rs`, `plant.rs`, `arch.rs`, `imported.rs`, `bricks.rs` (the Bricks form); a concern each: `canvas.rs` (a Canvas's picture: a file dropped or opened, read behind the window, and the generator's jobs), `texture.rs` (the Texture list's choice: `texture`, `set_texture`, and what a texture raised put back), `build.rs` (jobs, cancelling, failures, notes), `owed.rs` (the forms set down without bricks, a landscape's plants, built many at once behind the window, given their bricks in waves, each drawn apart on its own thread as `stand_in` shows it, `Part::drawn_apart`), `handles.rs` (dots, rings, arrows, grids, dragging), `joins.rs` (and a join kept a form apiece, `painting::Part`, so the view makes again only the forms it changed), `randomize.rs` (Randomize: `compose`, a pure function of the lawn's settings that also boxes and draws the lawn and makes its plants' forms, `landscape::sown`, run here by `randomize_lawn` or on its own thread by `begin_randomize`/`poll_randomize`, then `finish_randomize`), `drawing.rs` (each form's share of a join coloured and sorted into tiles on the join's thread, which the view adopts with `tiles::Tiles::adopt`), `history.rs` (undo, and paste, which sets down a group's forms together), `group.rs` (a pasted prefab's grids as forms of one group, moved as one: `carry`), `search.rs` (best fit), `turning.rs` (the rotation keys: R, Numpad 7 and 9, R held), `scale.rs` (Shift + drag of a size dot: the whole form scaled); `tests/` by the same lines |
| `panel.rs` | the side panel: `show`, the shared helpers (`helped`, `told`, `hint`, `seed_row`, `slider`, `decimal`, `pair`, `tick`, `note_line`), the colours |
| `panel/` | a file per form's controls: `landscape.rs`, `plant.rs`, `furniture.rs`, `maze.rs`, `pillar.rs`, `arch.rs`, `texture.rs`, `canvas.rs` (the Canvas's prompt, Generate, picture file, Block size or Detail, and Transparency); `world.rs` Save as World's button, name box and question; `tests.rs` |
| `help.json` | the panel's help for each control not in a settings table, by name |
| `mcp.rs` | the MCP server: the socket, the protocol, the tools list (`mcp_tools.json`, with each table's text put in) |
| `mcp/tools.rs` | `apply`: what each tool does |
| `mcp/tests.rs`, `mcp/tests/` | the protocol's tests; the tools' by form |
| `paint.rs`, `palette.rs` | colouring a form; the brick palette |
| `brz.rs`, `world.rs`, `store.rs`, `send.rs`, `gif.rs` | the game's prefab file (`brz/pasted.rs`: a prefab made elsewhere read as Bricks forms, a form to a grid, in one group; `bricks_by_grid` for tests), the game's world file (Save as World, `save_world`; the prefab's bricks), saved forms, reports and screenshots and the clipboard, GIFs (a saved one is put on the clipboard as a file; `gif/tests.rs` its tests) |
| `bricks.rs`, `tiles.rs`, `mesh.rs`, `material.rs`, `shaders/` | drawing: instanced bricks (OpenGL's: every brick of a shape in one buffer, written by copies on the card (`DYNAMIC_COPY`), each tile a range, each brick's form's place read from a table of forms, a call a run of tiles in view), tiles of ground, brick meshes, the shader (in its own files) |
| `turned.rs` | every form's parts on grids of their own (a curved wall's segments), each a set after the forms' own: made again when their form is built, painted or picked, their grids set each frame, and the form a pick of one lands on (`owner_of`) |
| `faces.rs`, `shown.rs`, `given.rs`, `through.rs` | which faces of a brick can be seen (the bits); the thread that works them out and hands each tile back with them, and each layer seen through with the faces glass of one colour hides (`Shown::seen`, `take_seen`); what the card has of each tile (a change shown at once with every face, the buried bricks near the camera); the bricks seen through, by tile, summed in any order and laid over the rest (weighted blended transparency) |
| `render/` | which renderer draws the view and why (`choose`, the panel's line), and the `Renderer` trait the frame loop draws through, with plain data; `gl.rs` the OpenGL renderer (three-d's objects, the edited form's bricks and the other forms' as two sets, the shadow map, picking, the panel through `egui_glow`, at most two frames ahead of the card: `AHEAD`); `sun.rs` its sun, three-d's directional light with the shadow map kept from cast to cast (its shader `shaders/sun.glsl`); `input.rs` the window's events as the editor's own `Frame`; `panel.rs` egui laid out apart from its painting; `vulkan/` the Vulkan renderer: `renderer.rs` (bricks by set and tile, the shadow map, the bricks seen through, picks, two frames in flight), `gpu.rs` (the device, a window's surface, buffers, images, pipelines), `store.rs` (blocks of bricks the card reads where they are written), `swapchain.rs` (the window's images, each frame blitted in), `panel.rs` (egui's pass), `shaders/` (GLSL with its `.spv` beside it, built by `build-shaders.sh`) |
| `camera.rs`, `floor.rs`, `ruler.rs`, `window.rs` | the view |
| `turn_cube.rs`, `eyedropper.rs` | the cube R held chooses a face of, drawn over the view; the pipette beside each colour (`panel::colour_button`), which the view's bricks give a colour to and a later 2D canvas can too |
| `memory.rs` | the computer's memory, and the most bricks a landscape's plants may be on it (`--most-plant-bricks`) |

## Checklists

**A setting of a form with a table** (the Landscape, Maze, Pillar,
Mosaic, Glass, Furniture and Plant). One entry at the end of the form's
table, `core/src/<form>/settings.rs` (the Landscape's is
`grass/settings.rs`): its doc, kind and range, default (and a new
form's only where it differs, with the reason), label, help and MCP
text. The save line, `Default`, `usual`, `clamped`, the help and the MCP
sentence follow from it. Then:
1. the code that uses it (for the Landscape `core/src/grass.rs`, `grass/land.rs`, ...);
2. one line in `editor/src/panel/<form>.rs`, `slider(ui, &mut g.x, &T.x)` or `tick(...)`, where it belongs, with any hook beside it (for the Landscape a change that sets other things goes in `state::follow_landscape`, a note in `State::NOTES`);
3. the save tests in `core/src/report/text.rs` (the literals and the version line);
4. `docs/features.md`, which names its control's label, and `docs/mcp.md`: a plain table's rows there are written from the table by `BRICKLOFT_WRITE_DOCS=1 cargo test -p brickloft-core --test layout`, and a table by kind's setting is named in its form's paragraph. `the_docs_hold_every_setting_of_every_table` fails until both are done.

**A setting with no table** (the stepping stones, an arch's legs, a
flower's `bloom` and a `pot`): the field, `Default` and
`clamped` in the form's core module; its place in `values` in
`core/src/report/fields.rs`; the control in `editor/src/panel/<form>.rs`;
`help.json`; the setting's paragraph in `editor/src/mcp_tools.json`;
`docs/features.md` and `docs/mcp.md`; the save tests in `report/text.rs`.

**A plant kind.** A `Kind` variant and a row of `PLANTS` in
`core/src/tree.rs` (the compiler and `tree`'s tests name what is missing);
how it is grown, in `tree.rs` or a file of its family in `tree/`; its title
and its setting labels in `editor/src/panel/plant.rs` (`plant_title` and
the `match`es by kind); its help lines (a line per kind) in the table's
help for fullness, count, bend and extras in `core/src/tree/settings.rs`,
and in `help.json` for the spread and the trunk (`tree_spread`,
`tree_trunk`); `docs/features.md`; a pinned print if it is planted by Randomize.

**A form.** A `Form` variant and its facts in `core/src/spec/form.rs`, its builder,
and its save word in `core/src/report/text.rs`; a `Menu` entry in
`editor/src/state.rs` (each `match` on `Menu` is exhaustive, so the compiler
lists the places), its start in `preset_settings`, its own work in
`state/<form>.rs`; its controls in `panel/<form>.rs`, called from
`panel::show`; its colours in `paint.rs`; the `form` list and its paragraph
in `mcp_tools.json`; `docs/features.md`, `docs/mcp.md`.

**An MCP tool.** An entry in `editor/src/mcp_tools.json` (with
`readOnlyHint` if it changes nothing); its arm in `apply` in
`editor/src/mcp/tools.rs`; a test in `editor/src/mcp/tests/`; a row in the
tools table of `docs/mcp.md`.
