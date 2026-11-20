# Plan: drawing many bricks at 60 frames a second

The user asked on 2026-11-20 for the editor to draw and edit very many
microbricks at a steady 60 frames a second on their card, an NVIDIA GeForce
RTX 4060 Ti driving a 1920 by 1080 display at 60 Hz. The Landscape form and
large forms are where it is slow today. The user runs the editor as a release
build, so the slowness is not an unoptimised build. Their rules for this work:
performance is not given up for WebGPU compatibility, and there are two
branches, one of them a Vulkan renderer.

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
- Nothing is skipped for being off the screen or behind other bricks: every
  tile is drawn every frame.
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

## Branch B: a Vulkan renderer

This branch draws the bricks with Vulkan through the `ash` crate, which is a
thin binding and compiles quickly. wgpu was considered and set aside: it is
large to compile, and it limits the renderer to what every platform shares,
which is the compromise the user ruled out. The egui panel is drawn into the
same Vulkan frame, and the window keeps winit. The browser build keeps the
OpenGL renderer.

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

The work in branch B is larger than in branch A, because the window, the
panel and every drawing call move off three-d. It starts after step 0 and
can take what branch A learns about visible faces and tiles.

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
