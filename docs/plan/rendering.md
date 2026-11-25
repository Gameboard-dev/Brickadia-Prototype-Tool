# Plan: drawing many bricks at 60 frames a second

The user asked on 2026-11-20 for the editor to draw and edit very many
microbricks at a steady 60 frames a second on their card, an NVIDIA GeForce
RTX 4060 Ti driving a 1920 by 1080 display at 60 Hz. The Landscape form and
large forms are where it is slow today. The user runs the editor as a release
build, so the slowness is not an unoptimised build. Their rules for this work:
performance is not given up for WebGPU compatibility, and there are two
branches, one of them a Vulkan renderer.

On 2026-11-20, with the step 0 numbers in hand, the user set the order:
the code is cleaned up and consolidated first ([consolidation.md](consolidation.md)),
and only then optimised. The Vulkan branch goes ahead, and the editor uses
it wherever the graphics card supports it outside a browser, falling back
to OpenGL elsewhere. The user also asked that chunking be used for the
processing of large forms, as for the caves ([caves.md](caves.md)), with a
sparse voxel DAG or HashDAG kept in mind for memory, though it is hard.

## What the editor does now

The form being edited is drawn instanced: each brick is ten numbers (a
corner, a size and a colour), and the vertex shader places a shared mesh for
each brick shape ([editor/src/bricks.rs](../../editor/src/bricks.rs),
[editor/src/shaders/brick.vert](../../editor/src/shaders/brick.vert)). A
large form is cut into tiles of about 16,000 bricks, and a touch of the brush
gives the card only the tiles it changed
([editor/src/tiles.rs](../../editor/src/tiles.rs)). The measurements in
[performance.md](../performance.md#frames-a-second) are of a lawn of 27,600
bricks: 273 frames a second with the whole lawn in view and nothing changing,
and 0.9 ms of the processor's time to issue a frame's drawing.

Four things are not done yet, and each costs more as the brick count grows.

- Every form other than the one being edited is drawn through three-d's
  `InstancedMesh` ([editor/src/lib.rs](../../editor/src/lib.rs)), which gives
  each brick a whole matrix and copies and converts every instance when any
  of them changes. performance.md measured that path at 11 to 17 ms for a
  lawn of 28,000 bricks.
- Every brick draws all six faces, though most faces inside solid ground or
  a solid form touch another brick and can never be seen.
- Nothing is skipped for being behind other bricks. (Step 0 found that the
  form being edited is already drawn only in the tiles the camera can see,
  `Bricks::draw`, and three-d leaves out each other form whole when it is
  out of view; the plan said every tile was drawn every frame.)
- Picking a brick under the cursor is worked out on the processor against
  the bricks, not read from the card.

## Step 0: measure first

Before any change, a measuring build records where a frame's time goes in the
scenes the user finds slow. It runs the release build hidden
(`--claude --hidden --port 0`) and records, for each frame:

1. the build of the form (core), when something changed;
2. turning built bricks into drawn ones (`State::painted`, colours, tiles);
3. filling the card's buffers;
4. the processor's time to issue the drawing, egui included;
5. the card's own time, from OpenGL timer queries (`GL_TIME_ELAPSED`);
6. the shadow map, when it is redrawn.

The scenes are the three the user named as slow on 2026-11-20:

1. a very large pine, and a very large oak (an oak at six times its usual
   size is 384,049 bricks);
2. a very large Landscape, stretched out, in Blades and in Plates;
3. a Smooth union with a large tree.

Beside them, for comparison with what performance.md measured: the 86,000
brick lawn, and a scene of several million microbricks made from several of
the above side by side. The Smooth union may be slow in building the join
rather than in drawing it; step 0 says which, and a slow join is fixed in the
core whichever branch is kept. For each scene it records the median frame
and the slowest 1% of frames, still and while flying, and the time from a
brush touch to its bricks on the screen. The numbers go into performance.md,
and both branches are judged against them.

### What step 0 found

Measured on 2026-11-20 ([performance.md](../performance.md#step-0-where-a-frames-time-goes),
with the timing in [editor/src/timing.rs](../../editor/src/timing.rs)):

- **Still and flying, the card is the bottleneck in every scene.** The
  processor spends 1.2 to 2.5 ms a frame, and issuing the drawing is 0.1
  to 0.6 ms of it. The card takes 5.5 to 7 ms for the large trees, 14.9
  ms for the Blades Landscape 1000 by 800 (1.57 million bricks, 34
  million triangles) and 19.1 ms with the large oak standing on it, which
  is under 60 frames a second.
- **The card is limited by triangles, not pixels.** Four times the pixels
  costs it 5 to 10% more; it draws about 2.4 million triangles a
  millisecond, and a brick is 21.6 triangles drawn non-indexed with every
  face.
- **Brushing a large Landscape, the processor is the bottleneck**, in
  work that grows with the whole form at every touch: colouring every
  brick (`State::painted`), the build, and sorting into tiles. On the
  Blades lawn 1000 by 800 a touch's frames take 400 to 500 ms and a touch
  takes 1.1 s to show. The card's part is 20 ms.
- **The Plates Landscape is slow in its build**, not in drawing: a flat
  one is a few thousand bricks, and a touch takes 570 ms to show on the
  one 1000 by 800, from builds of 100 to 300 ms.
- **The Smooth union is slow in building the join**, 2.9 to 3.8 s for a
  sphere of radius 150 in an oak three times its size, and then in
  colouring the joined bricks, 0.6 to 0.7 s on the window's thread. Drawing
  it is 6 ms of the card.
- A defect laid a Landscape too large to keep whole out again at every
  frame, 100 to 130 ms; it is fixed.

## Branch A: the OpenGL renderer, made fast

This branch keeps three-d and OpenGL and removes each cost in turn, measured
after each step:

1. Draw every form through the fast instanced path of `bricks.rs`, with one
   matrix for each grid instead of one for each brick.
2. Draw only the faces that can be seen. When a form is built, each brick
   gets six bits saying which of its faces touch nothing solid, and the
   vertex shader collapses the faces whose bit is clear. A brick with no
   face showing is left out of the buffers.
3. Skip tiles outside the view (a box test against the camera's frustum)
   and tiles hidden behind nearer ones (occlusion queries with conditional
   drawing).
4. Issue the drawing of all tiles and shapes with one
   `glMultiDrawElementsIndirect` call. It needs desktop OpenGL 4.3, which the
   card has; the browser build keeps the present calls.
5. Draw distant tiles simplified: a tile far from the camera is drawn from a
   merged surface mesh of its outside faces, built once when the tile
   changes.
6. Pick by reading the brick under the cursor from an ID buffer the card
   draws, so that a click costs the same whatever the brick count.

### Branch A, ranked by what step 0 says each saves

1. **The processor's work at each change, which is in neither branch's
   list.** Brushing the large Blades lawn spends 160 to 240 ms colouring
   every brick, 150 to 200 ms in the build's stage (a lawn too large to keep
   whole is laid out again once a build to find its edge), and 42 ms
   sorting into tiles, at every touch; the large union's join is coloured
   in 0.6 to 0.7 s. Colouring and sorting only the tiles a touch changed,
   asking the edge of the build itself, and keeping larger lawns would
   take a touch from 400 to 500 ms towards the 20 ms the card needs. This
   is the step that saves most, and it is the same whichever branch is
   kept. The join's own 3 to 4 s is in the core, likewise.
2. **Draw only the faces that can be seen (step 2), with fewer vertices a
   face.** The card is limited by triangles: 34 million take it 14 to 15
   ms. Every face of every brick is drawn, at 21.6 triangles a brick,
   non-indexed. Hidden faces inside the trees and the ground, and an
   indexed or stripped mesh for each shape, cut the card's work in
   proportion. This is the largest saving still and flying.
3. **Draw distant tiles simplified (step 5).** The large lawn seen whole is
   1.57 million bricks, most of them a pixel or less across; the frustum
   leaves all of them in. For the largest scenes this saves more than
   step 2 can, but costs more to build.
4. **Skip tiles hidden behind nearer ones (step 3).** The frustum part is
   done already. Occlusion helps the low views over a Landscape and the
   inside of a tree; skimming the large lawn the card still drew 873,000
   bricks in 9 ms.
5. **Draw every form through the fast path (step 1).** It saves no time in
   a steady frame: the card draws the other forms' bricks no slower. It
   saves the frames a form changes in: the large lawn made an other form
   took 393 ms in three-d's instanced mesh, and each arrival of the union's
   join 76 to 115 ms. It also ends the sorting of see-through bricks at
   every camera move (17.7 ms a frame for 150,000).
6. **One `glMultiDrawElementsIndirect` (step 4).** Issuing the whole
   drawing costs the processor 0.1 to 0.6 ms a frame. It would save less
   than that; it is last, and may be left out.
7. **Picking from the card (step 6)** was not measured: the scenes made no
   clicks on bricks. It goes by its own measurement when it is taken up.

The window's multisampling (4 samples) need not be weighed: the card's
time hardly changes with the pixels it fills.

### OpenGL's draw calls (gldraw45, 2026-11-22)

A landscape 2,000 by 400 planted at 100% (740 plants, each a form; 4.7
million bricks) drew at 165 to 320 ms a frame on OpenGL against 7 on
Vulkan. Each form was a set of its own and each set drew a call a shape a
tile through three-d: 7,165 calls a frame still, 9,850 flying, twice that
while the shadows were drawn again. A call was dear for two reasons:
three-d's `Program::use_vertex_attribute` and `use_instance_attribute` set
every attribute again for each call, switching the program off and on
round each one, and each set is an object of its own, its program and
lights set up again.

Now (`editor/src/bricks.rs`, `render/gl.rs`) there are two sets: the form
being edited, and every other form together. In a set, every brick of a
shape is in one instance buffer (corner, size, colour, form: 40 bytes) and
one bits buffer, whatever its tile and form, each tile a range; a tile
given fewer bricks keeps its range, a range no tile has is drawn not at all
(`GONE`), and the buffers grow and are put together again on the card
(`copyBufferSubData`), so nothing is kept on the processor's side but the
ranges. Each brick's form is its row in a table of forms, a float texture
of each form's matrix and the camera on its lattice, which `brick.vert`
reads with `texelFetch` (measured: no card time). The attributes sit at
fixed places (`layout(location = ..)`), so each shape's vertex array is
made once and serves the scene's, the shadows' and a click's programs; a
draw is the shape's tiles in the view joined into runs of its buffer (a gap
joined where it holds no more than 16,384 corners), a call a run, made
with glow inside three-d's `Program::draw_with`. A click's pick reads the
form from the hit's instance, which `brick.vert` makes the brick's form.

The table holds 128 forms a row. three-d's texture fill turns the rows
over, as for a picture, so the table is written from its last row; written
from its first, the forms past the first 128 were drawn where others
stand. A form new to the table is written into it even when it stands at
the origin unturned: compared only with the filler, a form there that was
not being edited was drawn nowhere until the camera moved, and cast no
shadow (glfollow47). The hidden test
`two_hundred_forms_are_drawn_where_they_stand` holds both: 200 forms, each
of one brick, are drawn pixel for pixel as one form of the same bricks, on
either renderer.

The sun's shadow map is made once and drawn again at each cast
(`render/sun.rs`, three-d's directional light otherwise word for word).
three-d's own made a new map at each cast and let the last go while the
card might still draw with it, and the driver then made the frame's next
framebuffer wait for the card: a median 16 ms after each of the 250 casts
while a planted landscape's plants arrive, now 1 to 2 (glfollow47,
docs/performance.md).

Why not the other ways: WebGL 2 has instancing but no multi-draw or first
instance, so a run is drawn from attributes pointed at its start, which
works in both; `glMultiDrawElementsIndirect` (step 4) is not needed with a
call a shape. Index buffers of only each brick's shown faces would at most
halve the corners (50 to 55% of the corners of the planted landscape's
bricks are on faces shown) for hundreds of calls more (1,524 sets of faces
shown among its bricks, 99% of them in 585).

Bricks are written to a staging buffer given anew and copied on the card,
not into the buffers drawn from, where the driver waited for the frame
before; and a tile that outgrows its range is put after the rest with an
eighth to spare, so that a lawn under the brush is rarely put together
again.

The buffers drawn from are made `DYNAMIC_COPY`: the card alone writes
them, by those copies. Made `DYNAMIC_DRAW`, NVIDIA's driver moved each new
one (a shape's buffers are made again each time they grow) from the card's
memory to the computer's once it was drawn from, its debug output said so
294 times a run, and each move waited for the card to finish everything
queued: three or four frames a run waited 107 to 449 ms while a planted landscape's
plants arrived (glstall50). And the processor gives the card at most two
frames it has not finished (`render::gl::AHEAD`, a fence at the end of
each frame, as Vulkan keeps two in flight): a hidden editor, which never
swaps, ran eleven ahead, so that any wait for the card was a wait for
eleven frames. The browser paces frames itself. The frame loop gives the
card at most 6 MiB of bricks a frame past the first group
(`OWN_FILL_BYTES`, beside its 6 ms), since a driver on a thread of its own
does the uploads after the window's clock has stopped.

Measured (docs/performance.md, "OpenGL's draw calls"): on that landscape,
174 calls still and 268 flying, frames 19.6 and 18.9 ms where they were
193 and 260, and the plants all given the card as they are built; a touch
of the brush on the lawn 300 by 240 as quick as before. What is left is
the card's own work on corners: the same frame at a quarter of the pixels
is as long, and Vulkan drawing every brick from its look's mesh as OpenGL
does (`BRICKLOFT_VULKAN_MESH=0`) takes 30.6 ms; Vulkan's 7 ms comes from
its mesh shaders, which emit only the faces shown.

## Branch B: a Vulkan renderer

This branch draws the bricks with Vulkan through the `ash` crate, which is a
thin binding and compiles quickly. wgpu was considered and set aside: it is
large to compile, and it limits the renderer to what every platform shares,
which is the compromise the user ruled out. The egui panel is drawn into the
same Vulkan frame, and the window keeps winit. The browser build keeps the
OpenGL renderer. In the desktop build the renderer is chosen when the
window opens: Vulkan when the card offers a Vulkan device with what the
renderer needs (mesh shaders are used where present and not required), and
OpenGL otherwise, with a line in the panel saying which is in use and why.
The choice sits behind one trait, so the rest of the editor does not know
which renderer draws it.

What Vulkan adds over branch A:

1. The card culls on its own: a compute pass tests every tile (later every
   group of bricks) against the frustum and a depth pyramid of the last
   frame, and writes the draw list that `vkCmdDrawIndexedIndirectCount` then
   draws. The processor issues a fixed handful of commands whatever the
   scene.
2. Mesh shaders (`VK_EXT_mesh_shader`, supported by the card) build each
   brick's visible faces on the card from the ten numbers, with no shared
   mesh per shape.
3. Buffers stay mapped, so an edit writes its bricks straight into memory
   the card reads, with no copy.

What step 0 says branch B must address:

- **Triangles, first.** The card is the bottleneck in every still and
  flying scene, and it is limited by the triangles it is given, not by
  pixels. Mesh shaders that emit only a brick's visible faces (item 2) and
  culling with distant tiles simplified are what would gain; a compute
  pass that only culls by frustum gains little, since the frustum is
  already applied by tile.
- **Not the processor's drawing.** Issuing the frame costs 0.1 to 0.6 ms,
  so a fixed handful of commands (item 1) saves at most that.
- **Mapped buffers (item 3) help the large first fill**, 269 ms for the
  1.57 million bricks of the large lawn and 393 ms through three-d's
  instanced mesh, but a touch fills 1 to 10 ms of buffers. The touch's 400
  to 500 ms are colouring, building and sorting on the processor, which a
  renderer does not touch: branch B must take that work from branch A's
  first step or it will brush as slowly as today.

The work in branch B is larger than in branch A, because the window, the
panel and every drawing call move off three-d. It starts after step 0 and
can take what branch A learns about visible faces and tiles.

## A DAG or HashDAG: not now (2026-11-20)

The user asked for a DAG or HashDAG to keep memory down, "though it would
be hard", after chunking, and only if memory or distant drawing needs it.
A sparse voxel DAG (Kämpe, Sintorn and Assarsson, 2013) stores each
distinct part of an octree once and points to it from wherever it
repeats; a HashDAG (Careil, Billeter and Eisemann, 2020) keeps those parts
in a hash table so that the volume can be edited. Both are made to be
drawn by casting rays through them.

The chunked volume ([core/src/volume.rs](../../core/src/volume.rs), see
[performance.md](../performance.md#the-chunked-volume)) measured what a
DAG would share, on the user's scenes (`cargo run --release -p
brickloft-core --example large -- volume`). "Unlike" is how many crossed
chunks differ from every other: a DAG of chunks keeps one of each.

| Scene | Chunks of 16 in its box | Wholly inside | Crossed | Unlike | Memory | A crossed chunk |
|---|---|---|---|---|---|---|
| Solid sphere of radius 150, single cells | 8,000 | 2,631 | 1,736 | 1,727 | 20.9 MB | 12.4 KB |
| The oak 6x, at its brick size 3 | 3,360 | 0 | 1,150 | 1,149 | 26.3 MB | 23.4 KB |
| Rolling ground 384 by 384 by 64, a bore through it | 2,304 | 1,010 | 854 | 846 | 11.0 MB | 13.2 KB |
| The lawn 1000 by 800 with its first two strokes, its ground as a volume | 24,528 | 4,561 | 6,579 | 1,523 | 165.4 MB | 25.7 KB |

Of a crossed chunk, 4 KB is a byte a cell for its brick, and the rest is
the samples of the cells the surface crosses, 16 bytes each. The samples
are wanted only to fit bricks. A chunk away from the stroke being made can
drop them and sample them again when a stroke reaches it, 0.27 ms a chunk
(a bore took 4.3 ms for 16). Without them the lawn as a volume is 26 MB,
and the caves plan's estimate for a landscape 1000 by 1000 and 200 tall,
12,000 crossed chunks and some 50 MB, stands. (The lawn's samples are
also more than they need be: its ground is a height surface made a
distance by its steepest slope, 2.18, over the whole lawn, which takes
cells two cells from the surface for crossed. A slope for each chunk would
halve them.)

What a DAG would save: on curved forms nothing, 0.1 to 0.5% of the
chunks being alike. On flat ground three quarters, since a flat stretch
of lawn is the same chunk over and over. A DAG shares smaller parts than
a chunk too, and would find more on flat ground, and little more on a
tree, whose leaves repeat nowhere.

Why not now:

- **Memory is not short.** The largest volume measured is 165 MB with its
  samples and 26 MB without; the machine has gigabytes.
- **Distant drawing is limited by triangles, not memory.** The card draws
  2.4 million triangles a millisecond whatever they are stored in (step
  0). A DAG helps drawing only through a renderer that casts rays through
  it in a compute shader, a third renderer beside branches A and B, and
  what the game is given is bricks in any case. Distant tiles drawn
  simplified (step 5) save the triangles with what is there.
- **Editing.** The volume samples a stroke's chunks again in milliseconds.
  A HashDAG edits too, but each edit hashes its nodes again and finds
  them in the table, and the bricks are still fitted from cells.

When to look again: if a volume's crossed chunks, without their samples,
come to a gigabyte (about 250,000 of them: a landscape some 4,000 cells
across with caves through it), or if branch B chooses to draw the far
field by casting rays.

## Visible-face bits, shared by both branches

Each brick instance given to the card carries six bits saying which faces
of its box can be seen. A set bit means the face is drawn, and a clear bit
means it is hidden.

| bit | face of the box |
|-----|-----------------|
| 0 | low end of axis 0 (x), looking towards −x |
| 1 | high end of axis 0, looking towards +x |
| 2 | low end of axis 1 (y), looking towards −y |
| 3 | high end of axis 1, looking towards +y |
| 4 | low end of axis 2 (z, up in `core`): the underside |
| 5 | high end of axis 2: the top |

The axes are those of the brick's box on the lattice, as the vertex shader
is given it (`brick_at` and `brick_size`, from `CellBrick::min` and `ext`),
before the form's matrix turns it. They are not the axes of the piece's own
turned frame: a wedge turned on its side still has bit 5 for the top of its
box.

A face is every triangle of the shape's mesh that lies in that side of the
unit box and looks out of it. A slope, a curved side, and a part's face
inside a composed piece belong to no side and are always drawn.

A face is hidden only when opaque corner-mask bricks whose opposite faces
lie in the same plane cover it wholly between them. A mask covers a side of
its box when the four corners on that side are among the corners it holds
(`brickloft_core::shapes::shape_info`). The inner corner holds seven
corners though its mask names three. See-through bricks never hide an
opaque brick's face. Among themselves, a see-through brick's face is hidden
where bricks of exactly its colour and alpha cover it wholly, by the same
test (`faces::seen_bits`, worked out for each layer on `shown`'s thread
when the frame loop makes it, the card keeping the layer it has until
the bits come, but for a recolour that moves bricks between the solid
tiles and the layer, which gives the layer at once with every face, as
the tiles are), so a block of one glass shows its outer faces only; faces
between two colours or two alphas stay (the user, 2026-11-21). Special pieces never hide a face: rounds, poles,
octagons, composed plates and studded pieces. Their own faces can be hidden
by a covering neighbour, since a stud is a mark on the face and not raised
geometry. A brick with no bit set is left out of the buffers, except near
the camera (below).

**Faces near the camera.** Within `given::NEAR`, 4 cells, of the camera
every face of a brick is drawn, its bits or not, so that from inside a
solid the bricks round the camera are seen, as LEGO Worlds shows them (the
user, 2026-11-21). The distance is from the camera to the nearest point of
the brick's box, on the set's lattice: OpenGL's `brick.vert` reads it
from the table of forms, `nearEye` (the camera on the form's lattice, and
the radius in w; see "OpenGL's draw calls"),
Vulkan's `look.vert`, `look.mesh` and `box.mesh` as the push constant
`eyeLocal`'s w (`nearEye` in `common.glsl`). The buried bricks, which are
in no buffer, are given within 8 cells of the camera as a tile of their
own (`given::Given::near`, the key `NEAR_KEY`, bits `BURIED`), picked again
when the camera has moved 4 cells or a tile's bits came; a pick looks at
the few tiles whose box is that near. Why 4: the lawns' and the trees'
bricks are 1 to 4 cells across, so 4 reaches past the brick the camera is
in to the ones round it; from outside a solid the faces drawn lie behind
its surface and change no pixel, while their number grows as the cube of
the radius.

The OpenGL renderer carries the bits in an instance buffer of their own,
`brick_bits`, a byte a brick, apart from the corner, size and colour: a
tile given again with the same bricks (the same allocation `given` holds)
is given only its bits, so that show-first's second giving of a tile and
its neighbours is a byte a brick and not 37. A brick given whose bits have
come to none stays in the buffers with bit 7 set (`bricks::GONE`), drawn
not at all, until the tile is given again in whole when nothing waits
(`Bricks::tidy`). A composed piece is drawn as several parts. A part's
side that lies on its brick's side takes the brick's bit; any other side of
the part is always drawn. The bits are worked out per tile when the tile is
laid out, in `editor/src/faces.rs`, against the bricks of the tile and of
the tiles beside it.

They are worked out on a thread of their own (`editor/src/shown.rs`): the
frame loop hands it each changed tile, and it hands the tile back with its
bits, and with the new bits of the tiles beside it, in one group, which
the frame loop gives the renderer through `Renderer::set_tile_shown`. Both
renderers read them. The thread keeps each tile's covering faces
(`faces::Index`) and changes them in place for the bricks that came and
went (`Index::update`), indexing a tile again whole only where most of its
bricks changed.

A changed tile is not kept from the card until its bits come: the frame
loop gives it at once, every face drawn (`editor/src/given.rs`, which keeps
what the card has of each tile), and the faces of the tiles beside it that
touch the box its bricks had are drawn too until its bits come, so that a
face a brick gone used to hide shows no hole meanwhile. An answer for a
tile asked for again since is left for the next. A touch is on the screen
when its tiles are given (`Shown::all_given`); pictures for Claude wait
until every tile has its own bits (`Shown::idle`).
They are on by default; `BRICKLOFT_FACE_BITS=0` draws every face, to
measure what they save. Worked out on the window's thread they made
brushing slower (docs/performance.md, "Branch A, fewer triangles" and
"Branch A, face bits off the window's thread").

### Branch B's design

Written on 2026-11-20, before the spike. The spike below says whether
the rest is worth building.

#### What a renderer must do

The editor today draws through three-d objects held in the frame loop
([editor/src/lib.rs](../../editor/src/lib.rs)): a mesh for each brick look
for the other forms, `bricks::Bricks` for the form being edited, sets for
water, glass and ghosts, the floor, the handles, the rings and the
arrows, the brick carried from the palette, the shadow map, a click's
pick, the screenshots and the panel. A renderer behind a trait must do
all of these, and the frame loop must say what to draw as plain data,
not as three-d objects. The trait, in `editor/src/render/mod.rs`, is
this, in outline:

```rust
pub trait Renderer {
    /// "Vulkan" or "OpenGL", and why this one was chosen, for the panel's line.
    fn chosen(&self) -> &Chosen;
    /// A set of bricks on one grid: the form being edited, or one other form.
    fn set_grid(&mut self, set: SetId, transformation: Mat4);
    /// A tile's bricks, each with its six visible-face bits, solid and seen through apart.
    fn set_tile(&mut self, set: SetId, key: tiles::Key, bricks: &[Drawn], faces: &[u8]);
    fn remove_set(&mut self, set: SetId);
    /// Cast the shadows again, from the bricks as they now are.
    fn shadows_due(&mut self);
    /// Draw a frame: the camera, the overlays and the panel's shapes.
    fn draw(&mut self, frame: &FrameScene, panel: PanelShapes) -> Result<(), String>;
    /// What is under a pixel: a handle, an arrow, a ring, or a brick of a set.
    fn pick(&mut self, pixel: (f32, f32), among: Pickable) -> Option<Hit>;
    /// The frame as drawn, with or without the panel, for screenshots, GIFs and Claude.
    fn read_pixels(&mut self, with_panel: bool) -> Vec<[u8; 4]>;
}
```

`FrameScene` holds the camera (view, projection, position, viewport),
the lights (fixed today: the sun, the fill and the ambient light), the
floor's matrix, the handles (a place, a size and a colour each), the
rings' and arrows' matrices when shown, and the carried brick. The
bricks themselves are retained: they are given once and changed by tile,
because a frame that gave the card every brick again would cost what
step 0 measured for the first fill, 269 ms.

The brick sets follow branch A's first step, every form through the fast
path with one matrix a grid: a set is one form's bricks on its grid,
in tiles, and each brick carries its look, corner, size, colour and the
six visible-face bits whose format branch A defined (in its section
"Visible-face bits, shared by both branches"). Seen-through bricks
(water, ice, glass, ghosts) are a part of the same set, drawn after the
solid ones.

The OpenGL renderer (`editor/src/render/gl.rs`) is today's code moved
behind the trait: the three-d objects of the frame loop, `bricks.rs`,
`material.rs` and the shaders, unchanged. The browser build has only
this one.

#### The window and its events

The editor already owns its winit window and event loop
([editor/src/window.rs](../../editor/src/window.rs), `Desk`), and makes the
OpenGL context from it with three-d's `WindowedContext`. Vulkan needs the
same window's native handle to make a surface: on Windows its `HWND` and
`HINSTANCE`, which winit 0.28 gives through `raw-window-handle` 0.5, a crate
the editor already builds through winit. So `Desk` keeps the window and
the event loop for both renderers and makes either an OpenGL context or a
Vulkan surface from it. A hidden editor has no surface at all under
Vulkan: it draws into images of its own, which Vulkan allows with no
window (OpenGL needed the hidden window only to have a context).

Two pieces of three-d need a GL context and are not used under Vulkan.
`FrameInputGenerator::generate` puts a GL context in each `FrameInput`, and
three-d's `GUI` paints egui with `egui_glow`. So the frame loop is given
a `Frame` of the editor's own (the events, the times, the viewport and
the pixel ratio, which is what it reads of `FrameInput`), and the events
are turned from winit's into three-d's and from three-d's into egui's
input by two short functions in `editor/src/render/input.rs`, written
after three-d 0.19's own (MIT). The OpenGL path keeps three-d's `GUI`.

#### The panel under Vulkan

No existing crate fits. `egui-ash-renderer` 0.13, the one maintained,
is built for egui 0.36 where the editor has 0.34 (from three-d 0.19), and
it depends on `thiserror`, a procedural macro crate, which the project's
rules exclude. egui's output is a list of triangle meshes with a clip
rectangle and a texture each, and a few texture changes a frame; drawing
it is one pipeline, a vertex and an index buffer filled each frame, the
font texture and a scissor a mesh. It is written in
`editor/src/render/vulkan/panel.rs`, with its two shaders in their own
files, blending in gamma space as `egui_glow` does, so the panel looks the
same under both renderers.

#### How Vulkan draws the bricks

- **Boxes by mesh shader.** A brick whose look is the whole box (mask
  `CUBE`) is most bricks of a lawn or a tree. A mesh shader
  (`VK_EXT_mesh_shader`) reads the brick's numbers and emits only the
  faces that look towards the camera and whose bit is set: three at
  most, two triangles each, where today a cube is 24 triangles (four a
  face, from its middle, for the edge lines). The edge line is worked out
  in the fragment shader from where the pixel lies on its face, which is
  what the middle vertex carried. A mesh shader also drops a brick
  outside the view, and a task shader drops a group of bricks.
- **The other corner masks by mesh shader too** (added after the spike,
  below): each look's faces in a table, a face emitted only if it looks at
  the eye and its bit is set.
- **Every other look by vertex shader.** Rounds, poles and studded
  pieces keep their mesh from `mesh::look_mesh`, drawn instanced as today, with a face number on each vertex so that the vertex shader
  collapses a hidden face (branch A's step 2 done the same way).
- **Without mesh shaders** the boxes take the vertex path too. Mesh
  shaders are used where present and not required.
- **Buffers stay mapped** in memory the card reads directly
  (device-local and host-visible, which the 4060 Ti offers with resizable
  BAR), so filling a tile is a copy into place.
- **Transparency.** Seen-through bricks are drawn after the solid ones,
  culled to their front faces, tested against depth and leaving none, by
  weighted blended order-independent transparency (McGuire and Bavoil,
  2013): each face adds its colour times alpha times a weight to one
  half-float picture and multiplies what comes through into its alpha,
  and adds its weight to a second; a pass over the frame lays the
  weighted mean over the solid picture (`through.rs`, `shaders/glass*.frag`;
  under Vulkan `seen.frag`, `glass_mix.frag`, `Vulkan::record_glass`). No
  order is kept. Drawn far to near by tile and layer, a pane of the form
  being edited was laid last whatever its place, and the user saw the
  panes of a stack go (2026-11-21); sorting every brick costs 17.7 ms a
  frame at 150,000 (step 0). Where every face a pixel passes through is
  one colour and alpha the picture is the one blending in order gives; in
  a stack of colours each adds its share. In a window, whose depth no
  other target can test against, OpenGL draws the solid bricks into a
  multisampled target of its own when anything is seen through, and lays
  the result on the screen.
- **Shadows.** A 2048 square depth map from the sun, cast again when the
  bricks change, as today, by the same brick pipelines with the sun as
  the camera, and sampled with the same filter as three-d's.
- **Lighting, studs and decals.** The fragment shader is today's
  [brick.frag](../../editor/src/shaders/brick.frag) with three-d's lighting
  (`calculate_lighting`), tone mapping and colour mapping written out in
  GLSL 4.5, so the two renderers give the same colours.
- **Picking.** A click draws the pickable things once more into a target
  one pixel large, writing which set and which brick, and reads it back;
  a click costs the same however many bricks there are.
- **Overlays.** The floor, the handles (spheres drawn over everything),
  the rings and the arrows are small meshes made once, drawn with a
  plain lit pipeline.
- **Screenshots and GIFs** copy the frame's image to a buffer the
  processor reads.

#### Choosing the renderer

When the window opens the editor tries Vulkan, unless it runs in a
browser or `--renderer gl` is given, and uses it if all of these hold:

1. the Vulkan loader is there (`vulkan-1.dll`), loaded at run time by
   `ash`, so a computer without Vulkan still starts;
2. a device offers Vulkan 1.3 (dynamic rendering, synchronization 2);
3. it has a queue that draws and shows on the window's surface, and the
   surface takes an 8-bit BGRA or RGBA format.

Otherwise it opens OpenGL as today. The panel says which and why in one
line, such as "Drawn with Vulkan (NVIDIA GeForce RTX 4060 Ti, mesh
shaders)", "Drawn with OpenGL: no Vulkan loader on this computer", or
"Drawn with OpenGL, as --renderer gl asked". `--renderer vulkan` that
cannot be met falls back the same way, and the line says it was asked
for and why it could not be had.

#### Dependencies

| Crate | Why | Compile cost |
|---|---|---|
| `ash` 0.38, `default-features = false`, features `loaded` and `std` | the Vulkan calls, loaded at run time | 18 s once, release or debug, then cached; it brings `libloading` 0.8 and `windows-link`, which the editor builds already |
| `raw-window-handle` 0.5 | the window's native handle | none: winit 0.28 builds it already |

Measured on 2026-11-20 by building `ash` alone in an empty crate.
Nothing else is added: no egui renderer (above), no memory allocator
(`gpu-allocator` 0.28 also brings `thiserror`, and the renderer makes a
few large allocations that need none), and no shader compiler. The
shaders are GLSL in their own files under
`editor/src/render/vulkan/shaders/`, compiled to SPIR-V by `glslc` from
the Vulkan SDK, with the `.spv` files checked in beside their sources and
a script to build them again (`build-shaders.sh`), so that building the
editor needs no SDK.

#### What the spike found

The spike is [editor/examples/vulkan_spike.rs](../../editor/examples/vulkan_spike.rs),
with its shaders beside it in `editor/examples/vulkan_spike/`. It builds
step 0's scenes through the editor's own MCP calls, takes the solid
bricks the editor would give the card (`State::painted`, in the tiles of
`tiles::Tiles`, each box from `special::each_drawn`), works out their
visible-face bits, and draws them five ways with Vulkan, timed by the
card's timestamps. It draws off the screen at 1920 by 1080 with no
multisampling, as step 0's hidden editor did, flat out. Run on
2026-11-20 on the user's machine:

```
cargo run --release -p brickloft-editor --example vulkan_spike -- blades1000 --out DIR
```

The five ways:

- **all**: what the editor does today, every face of every brick from its
  look's mesh, instanced, back faces culled. A cube is 24 triangles,
  72 corners, not indexed.
- **faces**: the same with hidden faces collapsed by their bits in the
  vertex shader. This is branch A's step 2 as planned.
- **indexed**: as faces, with the whole-box bricks drawn from an indexed
  cube of 24 corners and 12 triangles, the edge line worked out in the
  fragment shader. This is the most the vertex path can do for a box.
- **mesh**: the whole-box bricks built by a mesh shader that emits only
  the faces that look at the eye and are visible, at most three faces and
  six triangles a brick, the other looks as in faces.
- **meshall**: as mesh, with the other corner-mask looks (the wedges and
  corners, 41% of the lawn's bricks and 61% of the oak's) built by a
  mesh shader from their faces too, a face emitted only if it looks at the
  eye and is visible. Rounds, poles and studded pieces stay on the vertex
  path.

The card's time in ms, median and slowest 1%, with step 0's OpenGL time
for the same scene beside it:

| Scene | Bricks | Step 0, OpenGL | all | faces | indexed | mesh | meshall |
|---|---|---|---|---|---|---|---|
| Oak 6x, still | 384,117 | 6.5 | 3.70 / 4.73 | 2.99 / 3.96 | 2.36 / 3.22 | 1.89 / 2.76 | **0.59 / 0.93** |
| Oak 6x, flying | | 6.9 | 3.70 / 4.72 | 2.98 / 3.95 | 2.35 / 3.24 | 1.89 / 2.70 | **0.59 / 0.98** |
| Blades 1000 by 800, still | 1,570,752 | 14.9 | 13.62 / 14.11 | 13.20 / 13.65 | 9.29 / 9.78 | 5.55 / 6.56 | **1.53 / 2.30** |
| Blades 1000 by 800, flying | | 14.9 | 13.64 / 14.18 | 13.20 / 13.62 | 9.24 / 9.76 | 5.56 / 6.55 | **1.56 / 2.26** |
| Blades, skimming low | | 8.7 | 6.83 / 13.58 | 6.53 / 12.94 | 4.48 / 9.06 | 2.93 / 6.12 | **0.72 / 1.63** |
| Oak on the lawn, still | 1,954,801 | 19.1 | 17.12 / 17.75 | 16.14 / 16.56 | 10.32 / 11.09 | 7.51 / 8.16 | **2.07 / 2.74** |
| Oak on the lawn, flying | | 19.1 | 17.10 / 17.93 | 15.76 / 16.52 | 10.30 / 10.93 | 7.28 / 8.14 | **2.11 / 2.85** |

What this says:

1. **The vertex path is limited by the corners it shades, not by the
   triangles it draws.** The face bits hide 43% of the lawn's faces and
   take the triangles from 33.9 to 18.5 million, but the card's time
   falls by 3%: a collapsed face's corners are still shaded, 72 a cube.
   An indexed cube (24 corners) is what saves time on the vertex path,
   30% on the lawn. Branch A should know this: its step 2 as planned
   gains little on the lawn without fewer corners a face.
2. **Mesh shaders gain where the vertex path cannot.** Drawn alone, the
   lawn's 917,000 whole boxes take 0.53 ms by mesh shader and 3.2 to 3.7
   by the indexed cube. With the other corner masks built the same way,
   the large lawn takes 1.5 ms where the best vertex path takes 9.3 and
   OpenGL today 14.9, and the oak on the lawn 2.1 ms where they take 10.3
   and 19.1. That is a margin of 4 to 6 times over the best the vertex
   path does here, and 7 to 10 over today.
3. **Vulkan alone gains a little.** Drawn as today (all), Vulkan takes
   13.6 ms for the lawn where OpenGL took 14.9. The oak's 3.7 against 6.5
   is partly the spike's plainer lighting: no shadow map, no studs, a
   simpler light (see the caveats).
4. **Filling the card is quick with mapped memory**: the lawn's 1.54
   million bricks, 47 MB at 32 bytes a brick, are written in 13 to 20 ms,
   where step 0 measured 269 ms for the first fill through OpenGL.
5. **The pictures are the same** to within 0.1 to 1% of their pixels by
   more than 8 levels of 255, the differences along the edge lines, where
   a face of two triangles and a face of four from its middle round the
   line's width differently. The pictures are in
   `brickloft-notes/opt-vulkan24/` (`SCENE-MODE.png`), for the user to
   judge.

The caveats:

- The spike's fragment shader is plainer than the editor's (no shadow
  map, no stud marks, Lambert light in place of three-d's physical one).
  Step 0 found the card limited by triangles and not pixels, so this
  favours no mode, but the times are of the bricks alone: the panel and
  the shadow map come on top, as in step 0's "card: scene".
- The visible-face bits are worked out more simply than branch A's: only
  whole-box solid bricks hide a face. Branch A's hide a little more,
  which favours faces, indexed and the mesh shaders alike.
- The proxy for branch A runs on Vulkan, not OpenGL. Branch A's own
  numbers on OpenGL are the ones to compare with when they come.
- The card was shared with other programs (another branch's editor ran
  at times), so single runs varied by up to 20%. The table is one run of
  each scene with every mode in it; the order of the modes held in every
  run.

The spike beats the vertex path by a clear margin, so integration goes
ahead (milestones 3 and 4), with mesh shaders for every corner-mask look
and not only the whole box.

#### Integration (2026-11-21)

The frame loop draws through `render::Renderer` with plain data
(`editor/src/render/mod.rs`), and today's three-d drawing is
`render/gl.rs`, unchanged: its pictures match the code before to the
pixel. The window's events reach the frame loop as the editor's own
`Frame` (`render/input.rs`, from three-d's generator) and the panel is
laid out apart from its painting (`render/panel.rs`), so neither needs an
OpenGL context.

The Vulkan renderer (`render/vulkan/`) draws everything the OpenGL one
does (2026-11-21, brickloft-notes vulkan29): the solid bricks by mesh
shader (whole boxes and the other corner masks) or from their look's mesh,
lit as three-d lights them, with the sun's shadow map drawn as three-d's
`generate_shadow_map` draws it; the stud marks, a ramp's specks and a
round brick's ends (only the looks drawn from their mesh carry marks, so
the mesh shaders' fragment shader has none); the bricks seen through,
unlit and summed in any order (see "Glass in any order" in
docs/performance.md), each frame's copy of them written again only when
they change; the floor;
the dots, rings and arrows; the carried brick; a click's pick into a
target one pixel large; the panel and the recording mark by a pass of
their own; the pixels read back; the card's time by timestamps. The
visible-face bits come from `shown`'s thread (`set_tile_shown`), as
OpenGL's do, under the same `BRICKLOFT_FACE_BITS` switch. Two frames
are in flight, each with its own command buffer, fence and per-frame
buffers; a run of bricks a tile lets go is freed two frames later, so a
tile changing never waits for the card.

In a window it draws as in a hidden editor and copies the frame into the
window's swapchain at the end (a blit, FIFO), with four samples a pixel as
the OpenGL window has. Its pictures match OpenGL's to within edge lines
(below 1% of pixels on the step 0 cameras). The swapchain has been tried
on a hidden window (`BRICKLOFT_VULKAN_SWAPCHAIN=1`), with Khronos
validation and its synchronisation checks clean; a window that can be
seen was not tried by an agent. On 2026-11-21 the user asked for Vulkan to
be the default wherever it is supported, so `VULKAN_READY` and
`VULKAN_DEFAULT` are both true: unasked, the editor draws with Vulkan where
the card offers it, and with OpenGL where it does not or where Vulkan will
not open, with the panel's line saying why. The hidden-editor tests run on it with
`BRICKLOFT_TEST_RENDERER=vulkan`.

## How the branches are compared

Both branches run the step 0 scenes on the user's machine and report the
same figures. The target is 60 frames a second in the slowest 1% of frames
while flying and while brushing, at 1920 by 1080. The user judges which
branch to keep from the figures and from using each.

## Constraints

- No new dependency for branch A. Branch B adds `ash` and an egui renderer
  for it only if one exists that is small; otherwise the egui drawing is
  written in the branch.
- Shaders stay in their own files, never in Rust strings.
- `cargo test` passes on both branches, and the hidden-editor tests run on
  both.
