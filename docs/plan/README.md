# The plan: refactor and procedural-generation overhaul

This folder is the blueprint for a ten-phase overhaul of Brickloft: what is
removed, what is reorganised, what new procedural content is added, and the
local text-to-mesh service. It was written before any of that work began.
Each topic has a blueprint of its own, written after reading the code and,
where it adds rigour, the sources cited inline. This page holds the index,
every decision already made, what the research found that changes the plan,
and the questions still open.

The work happens on the branch `claude/procedural-gen-refactor-uvnjdw`, and
the user checks the result at the end of every phase. [Progress](#progress)
below says where each phase stands.

## Progress

Updated 2026-11-18. Commits are on `claude/procedural-gen-refactor-uvnjdw`
unless a branch is named. Work on a branch of its own is merged once the
user has judged its pictures.

| Phase | Status | What it delivered | Commits |
|---|---|---|---|
| 1. Research and plan | Done | this folder; the user's answers from the end of the phase | 55a3ef2, 7ae59fb |
| 2. Removals | Done | MarkovJunior, `wfc.rs`, `generate/`, the mesh trial and the import pane removed; the furniture styles and eight kinds removed; saves record their version and any other is refused | be55a2b to 9cf6028, d1bb7d9 |
| 3. Codebase audit | Done | the audit (audit-core.md, audit-editor.md) and its six editor fixes and core half | 4344e7f, 0cb74bd to d84048e, 1821bb6 |
| 4. Interface | Done | short tooltips shown over the whole line; a Tooltips switch remembered between runs; drop-downs in alphabetical order with Random and None first | cae9a4c |
| 5. Fixes and organisation | Done | the Randomize timing test; mazes larger with hedges 10 thick and a stepping-stone footpath; trunks with no shelf at the foot or where the oak divides; small reeds round a lawn's water; the Landscape form (saves version 3); plant categories, the Potted move and bare pots; the Conic arch in place of Parabolic and Bézier as a Spline mode; a spline gains dots when stretched | 2355ea8 |
| 6. Pole, round and octagonal bricks | Done | the pole, round and octagonal bricks and the rounded microbricks as bricks of their own (furniture.md Part 1): exporter, renderer, paste, counts; the coffee table on poles, round legs, tops and pedestals, the lamp's stem, the bar stool. Question 30 has a default | a73ad4c, 30dfb8a |
| 7. Brick placer and prefab paste | Done | the Bricks form, the palette, Move and Resize modes, turns, MCP tools; prefabs from the game pasted as Bricks forms and copied back unchanged, the missing-brick list; round bricks in LDraw's proportions; the square and round plates and thin lattice | 412f0e3 to the last commit on `placer` |
| 8. New content, then aligned grids stage 1 | In progress | Merged: the Pillar form and an arch's legs, with the user's fixes (Solomonic removed, smooth round columns at every width, an order too wide set to the one built with a note why); cacti and succulents (echeveria removed), fungi (four kinds, a troop at real size), small flowers and a climbing vine; potted plants kept to their pots, one Height, width and depth apart; a Size on every plant; Another on a trellis; the furniture (four grand chandeliers, the four-poster, the Tiffany lamp, the Staircase); Most cells in one form, a popup for build errors; side dots that grow with a brick; the bench's cushions, the four-poster's pillows and curtain panels, the Tiffany's first pass; the landscape's edge to its lowest brick, rough ground, river and pond sliders, a Leaves tick, planting and ground colours by climate, solid mushroom stems, a floating island.; reeds green in every climate; Stained Glass as a Kind of the Glass texture (a rose window or a geometric pattern, random or striped, the stripes in a colour order that does not repeat and never diagonal on a curve; shape first, so a stained form is the plain one brick for brick), glass on a spline lying flat, and an arched window's stray glass on its band taken off, plain glass too; a landscape's grown slope as ground to sculpt, its dots on its real edge, Max depth, banks to near upright, Curviness, and no Reach. Fixes of 2026-11-20 (`fixes11`): a texture brings its own colours and leaving one undoes what it raised, Reset this form resets texture and colours, Subject on a filled circle and a glass box, a ring's Fill ticked by glass, Poles hidden until built, a stained band over MCP striped along, a stained greenhouse's lead off the wall, an arched window on columns and a filled arch's missing-column note, a tube arch on legs, the brush dragged down the screen lowering in every view, a pond open to the edge standing at its rim and falling over it, new lawns about 144 by 96, and one Climate list for ground and plants. Then (plates11, merged): the game's studded brick and plate, ramp and ramp inner corner pasted, placed, resized by studs and plates, drawn with their studs, inlets and speckled slopes (a fine speckle, not dots, the user's correction), and written back (the user's two examples round-trip unchanged); and the Landscape's Style drop-down, Blades or Studded plates: the ground in studded plates on the stud grid, ramps by terrace width, the inner corner piece, microbrick outer corners and ramp aprons, grey ramps and wedges on rock, 0.073 of Blades' bricks, with two hybrids (blades by the water, tufts) in saves and the MCP, accepted by the user with one exception: the shore by ponds and rivers is still microbricks, to be laid in plates next. Then (water13): a pond dug to the edge full to its lip with a level channel of its water to the fall, and no fall that no water reaches; under Plates the shore, banks and beds in studded plates with each water surface on a whole plate, microbricks only where the outline cuts a square or water falls, and rivers 150% wide at the least (a narrower width set to it, with a note). The microbrick ground styles on `styles` were not chosen. Then (jungle12, merged on the user's approval): eleven jungle plants (kapok with plank buttresses, banana, tree fern, bamboo, liana, monstera, elephant ear, hibiscus, bird of paradise, heliconia, orchid) at real heights, and Tropical's landscapes planted in layers, canopy, understorey, ground and climbers on trunks, with no sunflower. Queued: bullseye panes in round microbricks, pictures from files, the hedge texture, glass Mode 2, the Tiffany on several grids | 0f5abe8 to 6a34b30 |
| 9. TRELLIS.2 and the PROMPT bar | Not started | | |
| 10. Victorian mansion | Strategy agreed | the integration strategy for each part, the Staircase kind and the first house's parts (victorian-mansion.md §7) | 60d0d99, 7a1353a |

Work done alongside the phases, at the user's request:

| Work | Status | Commits |
|---|---|---|
| The Regions fitter, chosen under Generation Type | Done | 7480174, 8f1bc34 |
| The coffee table, with a pane of glass in a wooden frame | Done | 9eacaa8 |
| Sunk mortar for bricks and cobblestone, on every face | Done | 51e6e7a, cf5dbf1 |
| Forms dragged into others are joined by a smooth union; Ctrl stacks them | Done | 8da02e0 |
| Added points only on the lawn's terrain; one Elevation brush | Done | 4bcbd0e |
| The colour wheel no longer closes as it opens | Done | 5bcdb14 |
| A blend or stripes shown on a form of any size | Done | 2324a07 |
| A glazed box: a hollow glass box with a pane set into each face, and an optional solid floor | Done | 59dcb22 |
| Colours with alpha, written as the game's glass; blend fades alpha; the glass texture's Transparency slider gone | Done | eee3ad3 |
| Back faces culled, tiles out of view skipped, glass seen through one face a brick | Done | 0c33918 |
| The Glass texture: geodesic domes in cubes only, corners 3, 5, 6 or 8, greenhouses, window grids, round windows | Done | 1af9ea2; see [glass.md](glass.md) |
| Glass Mode 2 (Poles): panes and bars on grids of their own | Planned, after phase 6 | |
| Hedge as a texture on any form, in place of the Hedge plant | Planned, after phase 5 | d1e2bb6 |
| Stud marks on the round bricks; the round and square dining plates and the thin lattice in their true shapes, from the user's screenshots measured by program | Done | 85525fd |
| The placer reworked: a brick bar in every form, drop with a live preview, arrows and drag to move, side dots to resize, Ctrl keeps the height; the drop and resize bugs fixed | Done | af3aac4, dc873aa |
| The editor run hidden for agents' tests: `--hidden`, `--port`, `--size`, and a `quit` tool | Done | 95cfe6c |
| The brick bar searched and scrolled in one row; placed bricks at half-microbrick positions, so that one can be centred on another; a pasted prefab one Bricks form | Done | aa98560, bf632b1 |
| A landscape's edge sloped down to the ground (a tick, on by default, and an Edge slope slider), so it no longer hovers on a sheer wall of soil; new lawns start 144 by 96 | Done | f6b56f1, a17c4e4; see [algorithm.md](../algorithm.md), The edge |
| Sizes to 25,000 and trunk width from 10%; placed bricks dragged reliably, their colour menu and the clipboard working, the round plate's wider lip, stud marks on the icons | Done | 439a07e |
| The editor's drawn floor at a landscape's own ground level, not under its deepest pond, so a sloped edge meets the floor (the user found it still hovering, 2026-11-18); the floor has holes over ponds below it; smaller resize dots on small placed bricks | Done | acd64b8, 813bd0d |
| A landscape's edge carried down to its deepest bed, so that its lowest brick, which the game rests a build on, is the edge's foot (the user, 2026-11-19: the edges still floated in the game): with the slope, a skirt past the outline; without, a wall at the outline; the editor's floor at the lowest brick of every form, with no holes | Done, on `land9` | |
| Rough ground: a Roughness slider (40% for a new lawn, 0% for one saved before it) that breaks raised and dug ground into terraces of uneven steps with lumps and dips, by the seed, leaving level ground level and the cliffs where they were (the user, 2026-11-19: a mound was "an ugly 1x1x1 microbrick diagonal staircase") | Done, on `land9` | |
| River width and Pond size, 50% to 300% (150% for a new lawn, 100% for one saved before them): streams from raised ponds wider at once, Randomize's river wider and its ponds larger by area (the user, 2026-11-19) | Done, on `land9` | |
| A landscape's own **Leaves can be walked through in the game** tick, on by default, set on every plant its Randomize places and followed by those not changed since (the user, 2026-11-19) | Done, on `land9` | |
| Planting reworked: a Climate (Temperate, Mediterranean, Desert, Tropical), each with its own kinds; trees in groves, bushes in clumps and rows, flowers in drifts with their companions; fungi under the trees they live with and brackets on large trunks; a density per group; each plant's own numbers drawn within its kind's (the user, 2026-11-19) | Done, on `land9` | |
| A Floating island mode: a rocky underside of lumps, ridges and hanging tips in place of the edge's slope, a Protrusion slider, rock in joined beds (the user, 2026-11-19) | Done, on `land9` | |
| The ground in each climate's colours, at once when the Climate changes: sand for the desert, olive for the Mediterranean, dark green for the tropics, chosen against each climate's plants; a ground of the user's own colours kept (the user, 2026-11-19) | Done, on `land9` | |
| Mushroom stems stay collidable when a plant's or a landscape's walk-through tick is on: only caps and gills are walked through, a bracket's stump solid as before (the user, 2026-11-19) | Done, on `land9` | |
| The landscape's extent: the slope grown by lowering is ground the brush shapes, the dots sit on the edge as built (out by the growth, in where a corner is rounded), Max depth caps the growth and a dig past it is said under the slider and over MCP, Edge slope to near vertical, no Reach slider or outline ticks (old strips open as the same area), a Curviness slider, new lawns start rounded (the user, 2026-11-19) | Done, on `land10` | |
| A progress bar for every operation that may be slow (large builds, meshes, Randomize, paste, export, GIF), shown after about a quarter of a second, with Cancel where a job can stop safely, and progress readable over MCP (the user, 2026-11-18) | Done | 4b43979, 8835434, 12b914c |
| Stained glass as a Kind of the Glass texture, in place of the furniture window: a rose drawn by rule on flat faces, coloured pieces on small faces, bands and domes; glass on a flat spline | Built on `stained`, awaiting the user's pictures; pictures from files, then prompts in phase 9, come in through the same picture map | see [glass.md](glass.md#stained-glass) |

Waiting on the user:

- The arched window's head (phase 8, stream A): the proposal, a cathedral
  layout for a head at least two fifths as tall as the window is wide and a
  round-window layout for a flatter one, is built as `glass::head` and
  awaits the user's ruling. A glazed arch's columns and plinths were
  decided as frame, with only the roof glazed on columns.
- Question 30: where a fixed brick and a resizable one fit equally,
  which is laid. Phase 6 chose a default, used until the user answers otherwise: a
  post, leg or stem is a pole; a seat, foot or top is the fixed round
  brick of exactly its size (`special::round_for`).
- After phase 6: whether the editor's pictures of the octagonal elbow,
  T and converter match the game, by pasting
  `special_bricks`' copy of `New Bricks` beside the original. Their
  shapes are inferred, not read from the game.
- On the furniture of stream C: whether a light inside a Tiffany shade
  lights the room in the game (question 26), and the two choices made
  for the user: 24 point lights at most to a chandelier, and its glass
  walked through (furniture.md Part 4).
- Before phase 10: a step's height and the steepest walkable slope,
  measured in the game (question 38), and the interview (question 37).

## The blueprints

| Blueprint | What it covers | Phases |
|---|---|---|
| [removals.md](removals.md) | Every file and reference that MarkovJunior, `wfc.rs`, the `generate/` program, the furniture styles, the mesh trial and the import pane take with them; a removal order that keeps the tests passing; how old saves load; the inventory for the codebase audit | 2, 3 |
| [architecture.md](architecture.md) | The Pillar form and its variants, pillars under an arch, the Bézier merge (a three-point Conic arch, Bézier as a Spline mode), the cathedral window in glass | 5, 6 |
| [plants.md](plants.md) | Plant categories, cacti and succulents, fungi, the potted plants moved out of Furniture, the Landscape form, the trunk audit | 5, 6 |
| [furniture.md](furniture.md) | Pole and round bricks beside the microbricks, the styles replaced by per-kind settings, the bar stool and tables, grand chandeliers, four-poster beds, the Tiffany lamp, pasting any prefab with a list of missing bricks | 2, 6, 7, 8 |
| [pictures-and-statue.md](pictures-and-statue.md) | Paintings with many subjects and brushwork after Van Gogh, original cartoon portraits, the statue with a subject and a pose | 6 |
| [trellis.md](trellis.md) | Prompt to picture to mesh on the player's own computer: the models, their licences and memory, the service in WSL2, the PROMPT bar | 9 |
| [glass.md](glass.md) | The Glass texture as built: domes, greenhouses, window grids and round windows; Mode 2 (Poles) handover | done; Mode 2 after 6 |
| [aligned-grids.md](aligned-grids.md) | The mesh to bricks converter turning its grid to suit the mesh (stage 1), and later splitting a mesh into parts on grids of their own (stage 2) | before 9; after glass Mode 2 |
| [victorian-mansion.md](victorian-mansion.md) | Background research and the interview questions; no design until the interview | 10 |

## Decisions already made

These are the user's decisions from the brief that started this plan. The
blueprints work within them and do not reopen them.

### Removals

- **MarkovJunior** (the Rule program form) goes entirely: the interpreter
  in `core/src/rewrite/`, its 169 model files, the editor's program panel
  and growth code, its MCP tools, docs and credits. It was slow, unwieldy,
  and its buildings were of low quality.
- **`core/src/wfc.rs`** goes. The search found nothing uses it (see
  removals.md §1).
- **The `generate/` program** goes, with its docs and the `exclude` line in
  the root `Cargo.toml`. TRELLIS.2 replaces it.
- **Furniture styles** go completely, the portrait frame's styling with
  them. Legs, backs and handles become settings of each kind or choices by
  seed.
- **`core/src/mesh/trial.rs`** goes, and whatever only it uses. The
  Imported form uses five things from it, which move to modules of their
  own first (removals.md §2.4).
- **The import pane** goes. A `.glb`, `.obj` or `.ply` file pasted or
  dropped on the window is converted whatever form is selected. Imported
  leaves the Form menu and stays as a form inside the program, so the result
  can still be edited.
- **MCP stays.** Its tools are updated for every form removed or renamed.

### Forms and organisation

- **Grass** becomes a form of its own named **Landscape**.
- **Plant** is grouped into categories: Tree, Flower, Bush, Potted, Fungi,
  Cacti & succulents. Potted plant, Hanging basket, Window box and the
  Trellis with its climber move there from Furniture; the Trellis keeps its
  name. Yucca moves to Cacti & succulents (the research agrees: plants.md
  §2.1).
- **Bézier** leaves the menu as a form. A three-point arch type takes its
  place for arch heads, and multi-point Bézier becomes a mode of Spline.
  Old saves keep loading (architecture.md §3).
- **Hedge becomes a texture** (the user, 2026-11-18), in the Texture
  list beside the patterns, for any form with a solid: a hedge along a
  Spline or Arc in place of the Hedge plant, a clipped box on a Cube, a
  topiary ball on a Sphere, an arch of hedge, a hedged ring or disc, and a
  maze's walls. It is grown by the code that already grows hedge over an
  arch and a maze (`core/src/tree/over.rs`), which takes any distance
  function. The Hedge plant leaves the Plant form, and the maze's own
  Hedge tick becomes the Hedge texture; its colour sets and its density,
  berries and seed move with it. A follow-up to phase 5, by a fresh agent
  once phase 5's own items are merged.
- **Pillar** is a new form with variants, each kept only where it is
  clearly distinct in bricks.
- **Arch** gets a tick that runs pillars from its two feet down to the
  ground, with an optional plinth, in the arch's own texture.

### New procedural content

The rug (`core/src/pattern.rs`) is the bar for intricacy throughout.

- **Cacti and succulents** and **fungi**, including giant mushrooms.
- **Paintings:** many more subjects (a city and Christmas among them),
  larger sizes, more detail as the size grows, and brushwork that takes Van
  Gogh as its reference.
- **Portraits:** original cartoon characters (cyborgs, ninjas and the
  like) built from cubes and fitted wedges, cartoonish and not formal.
- **A cathedral window in stained glass:** stretched to any size, with lead,
  saddle bars, armatures and tracery whose density is a slider; a plain pane
  in one colour when very small and more complex as it grows; written with
  the game's glass material; its head shaped by the three-point arch.
- **A Tiffany lamp.**
- **A statue** with two sliders of fixed designs: one for the subject, one
  for its pose.
- **Grander chandeliers and four-poster beds.**
- **Pole, round and hexagonal bricks** where a part is known to be
  cylindrical, placed by design and not by the fitter, with the exporter and
  renderer taught to handle them. The bar stool and tables are improved with
  them first. The exact asset names are looked up with the user.

### Prefab paste

- A prefab copied from Brickadia pastes into the editor showing its
  microbricks.
- Bricks the editor has no definition for are dropped and named in one
  message.
- Every missing asset name is added to a list kept from run to run.

### Interface

- All tooltips are rewritten in one short form: what the setting does, with
  its unit or range where that helps.
- A tooltip shows when the pointer is over the setting's label, its control
  or its "?".
- Tooltips can be switched off, and the switch is remembered.
- Every drop-down is in alphabetical order, with Random and None at the
  top.

### Fixes

- **Maze:** the defaults get slightly thicker walls and hedges and slightly
  wider gaps between rings.
- **Tree trunks:** no trunk may be too wide at its foot, with a test that
  holds every kind to it.

### Text to mesh

- **The route:** TRELLIS.2 (`microsoft/TRELLIS.2-4B`), which makes a mesh
  from a picture. A local text-to-image model goes before it, and the player
  sees one step with one progress bar.
- **Hosting:** one small Python HTTP service runs both models in WSL2.
- **The editor side:** the editor finds the service on localhost. A field
  labelled **PROMPT** is always visible at the top of the window. The
  resulting mesh takes the same path as a pasted model.
- **Docs and licences:**
  - Installation instructions, with graphics memory requirements.
  - Nothing leaves the machine.
  - A clear disclaimer that the project is not liable for what players
    generate.
  - Any use restrictions the model's licence requires to be passed on are
    included, and a licence that avoids them is preferred if quality allows.

### The Victorian mansion

- One style, the Victorian mansion, replaces the old WFC buildings. Each
  build is detailed and furnished, with rooms, windows and curtains inside
  and the style's features where they belong outside.
- It comes last. It depends on the furniture, the pillars, the stained
  glass and the lamps.
- The user is interviewed before anything is designed.

### The codebase

- After the removals, the code is audited for repetition and redundancy
  (`state.rs`, `spec.rs` and `tree.rs` first).
- The findings are reported before any large restructuring.

## Decisions at the end of phase 1

The user answered the phase-2 questions on 2026-11-17. Where these differ
from a blueprint, these stand.

### Saves

- **No compatibility layer.** A save the current reader cannot read whole
  is refused outright, with one message saying it was made by an earlier
  version of Brickloft. This replaces rules 1 to 5 of removals.md §2.7:
  - no Rule program form is skipped while the rest open;
  - no `program` key or style value is read and ignored;
  - no old form word is mapped to a new one in later phases (Bézier,
    Grass, the potted plants).
- Every save made before phase 2 carries a `program` line, so none of them
  opens after phase 2. That follows from the decision.
- The save text gains a `version` line. A missing or older version is
  refused with that message, instead of the `unknown key` that would fall
  out of the first line the reader no longer knows. The version goes up
  whenever a phase changes what a save holds.
- The reader's errors become one type, `ReadError`, in phase 3, with the
  rest of the audit (question 7). Phase 2 needed only one new message, for
  the version, and removals.md §3.7 says the enum should come whole or
  not at all.

### Furniture

- **The styles go, and the style word with them.** That means the Style
  drop-down (Modern, Farmhouse, Classical, Rustic, Industrial, Random), the
  style value in the save line, and the style word in MCP. MCP refuses the
  word (question 5).
- **Each kind keeps its own variations:** handles, legs, backs and the
  like, as settings of that kind or choices by seed.
- **Colours** are chosen by seed from colour-coordinated sets made for each
  kind. The panel does not name the sets.
- **The match button stays.** It copies the seed and the colours to the
  other pieces.
- **Near-duplicate and trivial kinds go.** The user asked for that rule
  without choosing the kinds, so these are this plan's choices:

| Removed | Why | What makes it now |
|---|---|---|
| Armchair | the sofa code with one seat | Sofa with **Seats** 1 |
| Sideboard | the cupboard code with a column of drawers | Cupboard, made low with drawers |
| Kitchen cabinet | the cupboard code under a worktop; no planned build has fitted units | Cupboard |
| Floor lamp | the table lamp's function with other proportions | **Lamp**, whose proportions follow its height |
| Pendant | a shade on a rod; the chandelier already draws one when small | Chandelier, made small |
| Stool | a board on four legs | Bar stool (phase 8), or Bench |
| Candlestick | a few bricks | none |

- **Kept:**
  - **Storage:** Bookcase, Cupboard, Chest of drawers
  - **Tables:** Dining table, Side table, Desk
  - **Seating:** Chair, Bench, Sofa
  - **Lights:** Lamp, Chandelier, Wall sconce
  - **Beds:** Bed
  - **Pictures:** Painting, Portrait
- **Brought back on 2026-11-18:** the **Coffee table**, at the user's
  request, with a pane of glass in a wooden frame; its legs became poles in
  phase 6.
- **Added later:**
  - **Tiffany lamp:** a kind of its own, not a shade on Lamp (question 26).
  - **Stained-glass window:** a furniture kind, not a form (below).
  - **Four-poster bed**, **Bar stool** and **Barrel**.
  - **Staircase** (2026-11-18): straight, dog-leg, L and spiral, the
    spiral being the straight stair twisted round a central post
    ([victorian-mansion.md](victorian-mansion.md) §7.4).

### The stained-glass window

> **Superseded on 2026-11-18.** The user moved stained glass into the
> Glass texture as a **Stained** mode, with lead round each piece, a
> subject on flat faces and a mosaic on curved ones; the arched window is a
> filled, glazed Arch with legs. See [glass.md](glass.md), "Stained glass".
> What follows is the furniture design it replaces, kept for its research.

The user asked for the window as a furniture item. This replaces the
`Form::Window` of architecture.md §4.2, whose head was shaped by the
three-point arch's dots.

- **Size:** any width and height, set by the furniture box; the box's depth
  is the glass's thickness.
- **Head:** built by the Arch form's own code, not by a curve of the
  window's own (the user, 2026-11-18). The head is the path
  `brickloft_core::curves::arch` returns for the two springings, the arch
  type and the rise, so every head the Arch form can make, the window can
  have: Round, Pointed, Triangular (a gable), Elliptical, Parabolic and
  Catenary, and any arch type added to the Arch form later. The arch's
  dots (its two feet and its crown) are shown in the view and dragged as
  on an arch, and the furniture box sets only the window's depth.
  - A **flat** head is the window with no arch: a Head tick, off.
  - The **shouldered** and **lean-to** heads are not arch types, so the
    window does not have them unless they are added to the Arch form.
    That closes the earlier open question of the shouldered head.
  - If the planned three-point conic arch (architecture.md §3) is added to
    the Arch form, the window gains it with no work of its own.
- **Lattice density:** a slider for the lead cames, saddle bars, armature
  and, in an arched head, the tracery.
- **Glass:** transparent and coloured, in the game's glass material, with
  the colours chosen by seed. What the glass shows depends on the size:

  | Size | Glass |
  |---|---|
  | small | one colour |
  | medium | an abstract pattern |
  | large | a church window's picture: figures and medallions |

  - Starting thresholds come from architecture.md §4.5: one colour under
    12 cells wide, a picture from 24 wide and 48 tall, abstract between.
    They are to be judged on renders.
  - A **Glass** setting can override the size rule: As its size has it,
    One colour, Abstract, Picture.
- **Dropped:** the four kinds (Lancet, Tracery, Perpendicular, Rose). The
  head setting covers the first three, and tracery appears by size in an
  arched head. The rose window is not among the user's heads.

### Pictures, after the user saw the sketches

- **Paintings and portraits are drawn with triangles,** as the user's
  example prefabs in `Brickadia/Examples/` are. In those, 65% to 84% of
  the bricks are wedges or ramps in the picture plane, many stretched to
  shallow slopes. The sketches were almost all squares. See the notes at
  the head of pictures-and-statue.md Parts 1 and 2.
- **Portraits vary their composition by seed:** the figure off-centre or
  turned, at more than one scale, in front of a scene.
- **A Glow choice** for a lit picture, as one example has.

### Paintings and statues from prompts

The user decided this on 2026-11-18, after seeing the hand-drawn sketches.
It replaces the drawn subjects of pictures-and-statue.md Parts 1 and 3.

- **A painting comes from a prompt.** The local picture model of the
  text-to-mesh service (Z-Image-Turbo) makes one picture from a brief,
  such as "sea sunset, squids, purple sky". The picture is cut to the
  painting's cells and colours and laid as pictures-and-statue.md Part 1
  lays them, with split cells and stretched wedges along every edge
  between colours and boxes inside, every brick coloured.
  - **Presets:** a list of briefs the seed picks from, for a player who
    does not want to write one. They include Van Gogh's manner ("thick
    swirling brushstrokes, after The Starry Night"), a city, a Christmas
    scene, seascapes and landscapes.
  - **The drawn subjects go:** the sunset, landscape and abstract in
    `pictures.rs` today, and the seventeen planned.
  - **Every machine builds the same bricks.** The picture is kept in
    the imports folder under a name made from its content, as a mesh is,
    and the save names that file.
  - **A picture file works without the service.** A PNG or JPEG dropped
    or pasted becomes a painting, so a player without the graphics card
    can still make one.
- **A statue comes from a prompt** through the mesh model, as any
  generated mesh does, onto an optional plinth. The planned statue with
  its subject and pose sliders (Part 3) is dropped.
- **When:** both need the service, so they move from phase 6 to phase 9.
  The triangle laying of Part 1 is built in phase 6 against picture
  files, so phase 9 only adds the prompt.
- **Portraits go the same way** (the user, 2026-11-18): a portrait comes
  from a prompt, with random presets of original cartoon characters for a
  player who does not write one. The drawn characters of Part 2 are
  dropped; Part 2's notes on varied composition become the presets'
  wording (off-centre, turned, a scene behind).

### The barrel

The user asked for a barrel, with an example prefab
(`Examples/Clipboard_2026-11-17_22-40-29.brz`). The example:

- 146 bricks, 8 by 8 cells across and 10 tall;
- brown staves of 1-cell wedges, rounded at the rim with triangle-corner
  and half-outer-corner wedges;
- dark grey hoops.

It is a furniture kind in Storage, built in phase 6 with the other new
pieces. As with the window, its detail grows with its size:
- the example's form when small;
- the staves' bulge drawn with stretched wedges, and more hoops, when
  large.

The design is to be written in furniture.md before it is built.

### The player

The user measured the player in the game:

| Measure | Microbricks | Game units |
|---|---|---|
| Height | 25 | 50 |
| Legs | 10 | 20 |
| Head | about 5 | about 10 |
| Width with arms | 16 | 32 |
| Collision width | 13 | 26 |

The code and victorian-mansion.md assumed about 30 cells. Furniture sizes,
the maze and the mansion's scale take 25 from now on. A step's height and
the steepest walkable slope (question 38) are still to be measured.

### The user's new example prefabs

The user built these in the game as models to match (2026-11-18). They
are in `Brickadia/New Examples/`.

| Prefab | Bricks | What it is built from | For |
|---|---|---|---|
| `Windowed.brz` | 2,120 | microbricks and wedges: 1,151 glass, 939 plastic, 30 metallic | the Glass texture (with the glass agent) |
| `Circular Window.brz` | 205 | microbricks, wedges and corner wedges, one `PB_DefaultPole` (4×4×1), all plastic | the Glass texture; the pole (phase 8) |
| `Creeping Vine.brz` | 224 | `B_Branch`, `B_Fern`, `B_Flower`, `B_Small_Flower`, round and octagonal plates | a climbing plant (phase 5, plants) |
| `Smaller Flowers.brz` | 94 | `B_Small_Flower`, `B_Fern`, micro wedges | smaller flowers (phase 5) |
| `Smaller Pond Reeds.brz` | 154 | micro wedges only | smaller reeds (phase 5) |
| `Smaller Sunflowers.brz` | 120 | `B_Small_Flower`, `B_Fern`, `B_Branch`, microbricks and wedges | smaller sunflowers (phase 5) |
| `Styled Bench.brz` | 172 | microbricks and wedges | the bench's look (phase 6, furniture) |

The flower, fern and branch bricks are fixed-size game bricks: they can be
placed and turned but not resized, so a plant built from them keeps their
sizes.

### Worktrees

- `brickloft-regions`: an agent is finishing and testing it on its own
  branch. It is merged after phase 2, and only once its measurements show
  it complete.
- `brickloft-genui`: deleted. Its work was all in `generate/`, which goes.

### Text to mesh

The user's card is an RTX 4060 Ti with 8 GB, with 32 GB of system memory.
The model is to be the most capable one that runs on that card, judged by
published benchmarks against memory and size. A non-commercial licence is
acceptable, since Brickloft is free and will never be sold. trellis.md was
revised for that card on 2026-11-17:

- **Mesh:** TRELLIS.2-4B stays, run in its low-memory mode with one model on
  the card at a time, at 512 voxels by default. A third party measured a
  peak of about 5.3 GB on an 8 GB card at its 1024 setting. That is one
  report, from another card, and is to be measured here.
- **Picture:** Z-Image-Turbo from a 4-bit GGUF copy (4.98 GB), with its
  text encoder on the processor. It is Apache-2.0 and not gated.
- **Hosting:** Docker Engine in WSL2, with WSL given 24 GB of memory. The
  TRELLIS.2 process reached 17.8 GB of system memory in the measured run.

## What the research changed

Findings that alter the plan as it was first written:

- **TRELLIS.2's README asks for 24 GB of graphics memory.** Its
  low-memory mode, measured by a third party, peaked at about 5.3 GB on an
  8 GB card, which is what the plan now relies on (trellis.md §1).
- **TRELLIS.2 is MIT only in its own code and weights.** Three parts of its
  usual install are not:
  - **RMBG-2.0,** the cut-out model, is non-commercial. BiRefNet (MIT)
    replaces it.
  - **nvdiffrast** has NVIDIA's non-commercial licence. A one-line patch
    removes it, and the mesh then carries its colours per vertex.
  - **DINOv3** is under Meta's licence. The weights come from timm's
    ungated copy, converted by the service.
- **The picture model** is Z-Image-Turbo, which beats FLUX.2 [klein] 4B on
  the published arenas and fits the card in 4 bits (trellis.md §2).
- **Hosting** recommended is Docker Engine inside WSL2, with an image built
  on the player's machine from a pinned recipe (trellis.md §3).
- **Every existing save names a rule program and a furniture style.** If
  the reader simply dropped them, no save made before phase 2 would open.
  removals.md §2.7 gives the new reading rules.
- **`mesh/trial.rs` is not self-contained.** About 520 of its 631 lines
  move to new modules and about 110 are deleted.
- **The trunk audit measured 87 of 270 builds too wide at the foot:** oak,
  willow, cherry, Scots pine and both palms. A trial fix brings all within
  the limit (plants.md §6).
- **No hexagonal brick was found** in public sources. The candidates are the
  pole, the round plate, and the round, octagonal and cone bricks. The fixed
  round bricks are 5, 10 or 20 cells across, which suits a stool's seat or a
  table's foot but not a chair leg (furniture.md §1).
- **The player's height in microbricks is not published anywhere.** The
  code assumes about 30. The mansion's scale (ceilings, doors, stairs)
  hangs on it, so it should be measured in the game before the interview's
  answers are turned into a design (victorian-mansion.md §3).
- **Porch posts are too thin for the pillar orders.** At 2 to 4 cells
  across they are below every order's threshold, so a mansion's porch can
  use only the Pier or Tuscan pillar; Ionic, Corinthian and Clustered suit
  only a large portico.
- **Two arch faults were found and fixed** before phase 2 began: a hole at
  the crown with a brick hanging below it, and later a point hanging from
  the soffit. The user saw both in the pictures that were made to check the
  pillar plan.
  - The arch is now laid symmetric about its own middle. Each foot moves
    half a cell outward to meet the lattice, where before the whole arch
    moved half a cell to one side (`lay_band` in `core/src/spec.rs`).
  - A half-full cell under a crown is left empty (`fit_planar`).
  - Both changes have tests that fail without them.

## Variants recommended for dropping

Each blueprint gives its reasons. The short version:

| Blueprint | Recommended to drop | Why |
|---|---|---|
| Pillars | Roman Doric as a kind, Composite, Art Deco | Roman Doric becomes a Base setting on Doric; Composite looks the same as Corinthian below about 40 cells across; Art Deco adds nothing in bricks |
| Windows | Plate, Y-tracery and flowing tracery as types | They become size stages of Tracery |
| Cacti | Golden barrel, hedgehog, Sempervivum, Haworthia | Merged into other kinds or colour sets |
| Fungi | Stinkhorn, bonnet; honey fungus, oyster and the other brackets as separate kinds | The bonnet is a small ink cap at brick scale; the stinkhorn is a morel on a tall stalk, and its likeness is unwanted in a game build; the rest are merged |
| Tables | Refectory, Pembroke | A long Legs table; a drop-leaf |
| Chandeliers | The Regency and Empire split, "crystal" as a design | Merged into Basket; crystal drops are on every design |
| Beds | The lit à la polonaise | Distinct, but no planned build needs it |
| Paintings | Winter village, Starry Night and sunset as subjects; drawbridge, bedroom, irises, orchard, night café | Time of day and season become settings; the rest repeat other subjects |
| Portraits | Witch, samurai, diver, explorer, firefighter, caped hero | Each comes out as another character at portrait sizes (the samurai as the knight, the firefighter as the cowboy); the caped hero leads too easily to a known character |
| Statue | The bust turned; the horse standing; the lion statant, salient and dormant | Each measured within 0.05 of another pose's outline |
| Text to image | TRELLIS-text-xlarge, FLUX.1-dev, SDXL, SD 3.5, PixArt, Sana, HiDream | Licence or size |

## Open questions

The questions are grouped by the phase they block. The first group has to
be settled before phase 2 starts. Each blueprint gives the background to its
own questions.

### Before phase 2: removals

Questions 1 to 7 were answered on 2026-11-17. See "Decisions at the end
of phase 1" above.

1. Which furniture to keep: near-duplicate and trivial kinds go.
2. The worktrees: regions is finished and tested by an agent, and genui is
   deleted.
3. A save holding a Rule program is refused whole.
4. A save with a style is refused whole, like every save from before
   phase 2.
5. MCP refuses the style word.
6. The match button stays.
7. `ReadError` comes in phase 3 (moved from phase 2: see the decisions).

### Before phase 5: fixes and organisation

8. **Arch pillars:** is "the ground" z = 0 or the floor the editor draws
   under the lowest form? Should the pier carry an impost? On a tilted grid,
   grey the tick out?
9. **The arch list:** is Parabolic still wanted now that the Conic arch at
   weight 1 is the same curve?
10. **Spline's Bézier mode:** should it offer Closed? Should it have a
    "Make it an arch" button?
11. **Reeds:** Bush, Flower, or Landscape only?
12. **Category order:** alphabetical, as the drop-down rule says, or the
    user's order (Tree, Flower, Bush, Potted, Fungi, Cacti & succulents)?
13. **Potted:** offer a bare pot? Title the category "Potted and trellis"?
14. **Landscape:** save "Foliage density" and the landscape number in the
    form? Should another Randomize keep the first view's facing? Should
    fungi be part of Randomize?
15. **Trunks:**
    - Is 1.4 right for the coconut palm, against 1.3 for every other trunk?
    - Do the buttress ridges stay?

Answered on 2026-11-18, before phase 5 began:

- 8: the arch's pillars always reach down to the floor (no length
  setting). The impost is an optional tick. The Pillars tick is greyed
  out on an arch that is uneven (tilted off level).
- 9: Parabolic leaves the arch list; the Conic arch at weight 1 is the
  same curve.
- 10: Spline's Bézier mode offers neither Closed nor a "Make it an arch"
  button.
- 11: Reeds go in Bush.
- 12: every drop-down is alphabetical, the plant categories, the plant
  kinds and the furniture groups among them.
- 13: Potted offers a bare pot.
- 14 and 15, left to the phase's judgement: the Landscape saves its
  foliage density and landscape number in the form, and another Randomize
  keeps the view's facing; fungi join Randomize once they exist (phase 6).
  The coconut palm keeps its limit of 1.4, and the buttress ridges stay,
  shortened as plants.md §6 proposes. The user can overrule any of these
  on the pictures.

### Before phase 6: pole, round and octagonal bricks

29. **The asset names and size rules.** The user put one of each new
    brick in `Brickadia/New Bricks/Clipboard_2026-11-18_08-37-27.brz`
    (2026-11-18). Read from it:

    | Kind | Assets | Size |
    |---|---|---|
    | Round | `B_1x1_Round`, `B_1x1F_Round`, `B_2x2_Round`, `B_2x2F_Round` | fixed (basic bricks); F is the plate |
    | Octagonal | `B_1x_Octo`, `B_1x_Octo_90Deg`, `B_1x_Octo_T`, `B_1x1F_Octo`, `B_2x_Octo`, `B_2x_Octo_90Deg`, `B_2x_Octo_T`, `B_2x2F_Octo_Converter_Inv` | fixed; straight, elbow and T pieces, as for pipes |
    | Rounded microbricks | `PB_DefaultMicroRoundHalf`, `PB_DefaultMicroRoundCorner` | procedural, so resizable (seen at 1×2×1 and 1×1×1) |
    | Pole | `PB_DefaultPole` | procedural, so resizable; not in this file but in `New Examples/Circular Window.brz`, at 4×4×1 |

    - A second file, `New Bricks/Clipboard_2026-11-18_15-39-57.brz`, adds
      three procedural bricks the user says resize in four directions:
      `BP_SquarePlate` (10×10×2), `BP_RoundPlate` (10×10×2) and
      `BP_LatticeThin` (10×10×1). Added in phase 7, with the round
      bricks' true profiles (the 1x1 Round's indent at its foot, the round
      plate's raised lip) and one Pole in the palette, resized in every
      direction.
    - No hexagonal brick is in the file. The user confirmed that the
      octagonal bricks are what "hexagonal" meant (2026-11-18), so phase 8
      is pole, round and octagonal bricks.
    - The two rounded microbricks are procedural, so a leg or post of any
      size can be rounded with them, where the fixed round bricks fit only
      a seat or a foot (the research note above).
    - Every brick in the file stands on the same floor (the microbricks,
      1 cell tall, have their middles 1 game unit up), so each fixed
      brick's height follows from the height of its middle: the round
      bricks are 6 cells tall and their plates (F) 2; the 1× octagonal
      pieces 5 and the 2× pieces 10; the octagonal plates 2. The widths
      are taken from the names (1× is one stud, 5 cells; 2× two, 10 cells)
      and the octagonal pieces read as cubes, as pipe pieces are. The
      bricks phase confirms each against the game's own outline.
30. **A basic brick or a procedural one:** where both fit exactly, should
    the exporter prefer the basic brick? Not answered. Phase 6 uses a
    default, which is easy to change (see `special::round_for`): a design
    asks for what it means. A post, leg or stem is a pole at any length;
    a seat, foot or top is the fixed brick where one is exactly its size.

### Before phase 7: the brick placer and prefab paste

Settled when the phase began (2026-11-18), the user to overrule:

- 27: the missing-brick list is kept in the per-device folder phase 4 made
  (`places::device()`, `%LOCALAPPDATA%\brickloft\missing-bricks.txt`).
- 28: a basic brick whose shape is a box (a 1x1 brick, a plate, a tile) is
  shown as a box of its true size, from `brdb`'s sizes, not dropped; the
  missing list names only what the editor cannot draw. The list is shown
  in the editor. A pasted group is edited brick by brick (the user asked
  for the placer).


27. **Where the missing-brick list is kept.** The brief says the editor's
    own folder. The project rule is that nothing is written beside the
    program.
    - furniture.md proposes `Documents/brickloft/missing-bricks.txt`.
    - trellis.md proposes a per-device folder (`%LOCALAPPDATA%\brickloft`)
      that the tooltip switch and the service's token could share.
28. **Pasted bricks:**
    - Should full-size box bricks show as plain boxes or be dropped?
    - Should the list be visible in the editor?
    - Can a pasted group be edited brick by brick?

### Before phase 8: new content

16. **Pillars:**
    - Composite as a Corinthian setting, or not at all?
    - Is Papyrus wanted?
    - A colonnade (a count and spacing) on the form?
    - An entablature running out to meet the next pillar?
    - Answered when phase 8 began (2026-11-18): a Colonnade (count and
      spacing) and an Entablature, yes; Composite as a setting on
      Corinthian, yes; Papyrus dropped.
17. **The window** (now a furniture kind; see the decisions above):
    - Does "sloped" mean a head of two slopes meeting at a point, or one
      slope from side to side?
    - Chamfered stone bars?
    - Painted faces on figures?
    - Square-headed Victorian sashes in the same form?
    - Should glass stop a player?
    - Which glass intensity looks like stained glass in the game?
18. **Cacti:**
    - All thirteen kinds at first, or nine?
    - Joshua and quiver tree forms as a Trunk setting?
    - The saguaro drawn thicker than life so its ribs show?
    - Answered (2026-11-18): the nine most distinct kinds, not all
      thirteen; Joshua and quiver tree forms as a Trunk setting, yes; the
      saguaro drawn thicker than life so its ribs show, yes.
19. **Fungi:**
    - Mushroom houses with a door and windows at house scale?
    - Is dropping the stinkhorn and the bonnet acceptable?
    - Answered (2026-11-18): no mushroom houses; the stinkhorn and the
      bonnet dropped.
20. **Paintings:**
    - Do old paintings keep their exact drawings?
    - A Raised strokes tick?
    - Is the list of seventeen subjects right?
    - Night and dusk colours derived by a tint, or made by hand?
21. **Portraits:**
    - Is the list of twelve characters right?
    - A relief-bust tick?
    - Hands and a held prop at large sizes?
22. **Statue:**
    - Should the bust's second slider choose dress rather than pose?
    - A full column under the statue?
    - An eagle as a sixth subject?
    - Verdigris as a material, or as a weathering amount?
23. **Furniture** (Coffee table and Armchair go; see the decisions above):
    - A Frame setting (wood or metal)?
    - Bar stool as a kind, or a Base setting on Stool?
    - Tilt-top as a tick?
    - Castors?
24. **Chandeliers:**
    - Eight point lights at most, or fewer and stronger?
    - Can drops be walked through?
    - Keep the plain Brass design?
25. **Beds:**
    - Curtains drawn as a choice?
    - The Elizabethan design?
    - Four-poster as a design on Bed rather than its own kind?
    - Answered (2026-11-18): chandeliers' number of lights and their
      detail grow with the chandelier's size; the plain Brass design is
      removed. Beds: curtains optional; Elizabethan among several styles.
    - Built in stream C (2026-11-18): lights up to 24 to a chandelier,
      by its size; drops and beads walked through; the four-poster a kind
      of its own, as the plan chose. See furniture.md Parts 4 and 5.
26. **The Tiffany lamp** (a kind of its own):
    - Does a light inside a glass shade light the room in the game?

### Before phase 9: TRELLIS.2

31. **Graphics memory:** settled by the user's card (8 GB). The fit rests
    on one third-party measurement; trellis.md §7.2 lists the measurements
    to take on the 4060 Ti first. Should TRELLIS.2's low 3D Arena score be
    checked in bricks first, using the arena's published meshes?
32. **nvdiffrast:** is a patch file in Brickloft acceptable to remove it?
33. **The image:** build it on each machine (recommended), or publish a
    prebuilt one?
34. **DINOv3:** settled: the service converts timm's ungated copy, so
    no Hugging Face account is needed (trellis.md).
35. **MCP:** should Claude be able to start a generation?
36. **Wording and settings:**
    - Is the disclaimer's wording right?
    - Port 7879 fixed, or a setting?
    - Should the bar show the picture beside a failed job?

### Before phase 10: the Victorian mansion

37. The 34 interview questions in
    [victorian-mansion.md](victorian-mansion.md) §5, grouped as:
    - style
    - scale and size
    - the exterior
    - the rooms and their furniture
    - what the panel sets and what the seed decides
    - the brick budget
    - stability across versions, and MCP
    - the first version
38. Before the interview: measure a step's height and the steepest slope a
    player can walk up, in the game. The player's size is measured (above).
39. The integration strategy of each part of the house, which the user
    asked to settle before the mansion itself (2026-11-18): floor plan,
    proportions, levels and staircases, windows and doors, plants, the
    porch with brackets, and the roof. A proposal for each, and four
    questions on it, are in [victorian-mansion.md](victorian-mansion.md)
    §7. Answered on 2026-11-18: the split, the order and parts as forms
    agreed; the first house's parts chosen in §7.11.

## Phase order

1. Research, this blueprint, commit.
2. **Removals:** MarkovJunior, `wfc.rs`, `generate/`, styles, `trial.rs`,
   the import pane, and the furniture not kept.
3. **Codebase audit:** a report of the findings before any large
   restructuring.
4. **Interface:** tooltips, hover over the whole row, the tooltip switch,
   drop-downs in order.
5. **Fixes and organisation:**
   - Maze defaults, trunks.
   - The Landscape form, Plant categories and the potted move.
   - The Bézier merge.
6. **Pole, round and octagonal bricks** in the exporter and renderer; the
   bar stool, tables and plants that use them.
7. **The brick placer and prefab paste** (the user, 2026-11-18): a
   palette of brick icons dragged into the view; a Bricks form of single
   bricks that never overlap on one grid and never join by smooth union;
   Move and Resize modes, snapped to the grid, resizing only as the game
   allows each brick; a pasted prefab becomes such a form, with the list
   of missing bricks.
8. **New content:**
   - Pillars and arch pillars.
   - Cacti and succulents, fungi.
   - The triangle laying for paintings and portraits, from picture files.
   - Stained glass as a Glass mode (mosaic; subjects from picture files),
     the Arch's Filled setting for the arched window, the Tiffany lamp,
     chandeliers, four-poster beds.
   - The Staircase, with its spiral.
   - Then aligned grids stage 1: the mesh converter turns its grid to suit
     the mesh, before the statues of phase 9 are made from meshes
     (aligned-grids.md).
   - After glass Mode 2: aligned grids stage 2, a mesh split into parts
     on grids of their own (aligned-grids.md).
9. **The TRELLIS.2 service** and the PROMPT bar; paintings, portraits
   and statues from prompts.
10. **The Victorian mansion,** after the interview and once the strategy
    for each of its parts is settled (question 39). Built in steps, each
    judged on pictures: the plan, the stair, the roof, the porch, windows
    and doors in walls, the plants, then the whole house.

The brick placer joined prefab paste and both moved ahead of new content
at the user's request (2026-11-18). The bricks phase was moved ahead of new content at the user's suggestion
(2026-11-18): the new furniture uses the pole, round and octagonal bricks
(the coffee table's legs, the staircase's central post, stools' seats, the
porch's turned posts), so each piece is built with them from the start and
not rebuilt after. The other plan documents (furniture.md and the rest)
were written before the move: there, "phase 6" means new content and
"phase 8" these bricks.

`cargo test` passes at the end of every phase, and the docs and the MCP
tools are updated as forms change.
