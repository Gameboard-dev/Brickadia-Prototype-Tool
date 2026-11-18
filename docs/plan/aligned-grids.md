# Blueprint: brick grids aligned with a mesh

This blueprint covers an improvement to the mesh to bricks converter that
the user proposed on 2026-11-18. A mesh turned at an angle to the brick
grid is fitted today on the grid as it stands, so every wall and floor of
the mesh crosses the grid at a slant and is built as steps. The proposal
turns the grid to suit the mesh, and later splits a mesh into parts that
each get a grid of their own.

| Stage | What it adds | When |
|---|---|---|
| [1. One grid, turned to suit the mesh](#stage-1-one-grid-turned-to-suit-the-mesh) | before fitting, the angle of the grid that suits the mesh best, found from the directions its faces point in | before phase 9 |
| [2. Several grids](#stage-2-several-grids) | a mesh split into parts at different angles, each on its own grid | after glass Mode 2 |

## The problem

A Brickadia brick stands square to its grid. A wall of a mesh that is
square to the grid is built as a few long bricks; the same wall turned 10
degrees about the upright is built as a staircase of short bricks, one
step for every few cells along it, with a sloped piece in each step where
the fitter can use one. The user's example is a figure turned 10 degrees:
it is fitted with more bricks, and less closely, than the same figure
turned square.

The game does not need a build to stand on the world's grid. A form in
the editor can already stand on a grid of its own at any angle
(`Spec::grid`, a quaternion, with `grid_at` and `on_grid`), and the
exporter writes each such grid as a frozen brick grid in the save file
(`editor/src/brz.rs`, the test
`a_form_at_an_angle_is_copied_on_a_grid_of_its_own`). What is missing is a
way to choose the angle for the user.

## Stage 1. One grid, turned to suit the mesh

### Finding the angle

Man-made shapes have most of their surface facing a few directions at
right angles to each other: the walls, floor and roof of a building, the
sides of a box. Computer vision calls such a set of three directions a
Manhattan frame, after the street grid
([Coughlan and Yuille 1999](https://doi.org/10.1109/ICCV.1999.790349)).
The grid that suits such a mesh is the one turned to its frame.

The frame is found from the mesh's faces in one pass:

1. Each triangle gives the direction it faces and its area. The
   directions are gathered on a sphere, each weighted by its area, so a
   large wall counts for more than many small facets.
2. The strongest cluster of directions is taken as the first axis of the
   frame.
3. The strongest cluster at right angles to the first is taken as the
   second; the third is square to both.
4. The grid is turned so that its axes lie along the frame's.

For a mesh of a hundred thousand triangles this is a few milliseconds,
far less than the fitting itself.

### Only about the upright, by default

By default the grid is turned only about the vertical axis. A statue or a
building turned by 10 degrees is almost always turned about its upright,
and a grid kept level keeps the model's base flat on the game's floor,
where a tilted grid would set it down on one edge. The upright constraint
also makes the search simpler: only the directions of the faces that
stand upright matter, and the angle is found on a circle, not a sphere.
Turning about all three axes is an option for a model that is tilted as
well.

### Checking that it pays

A rounded or organic mesh has no strong directions, and any angle suits
it about as well as any other. So the angle found is only a candidate.
The mesh is fitted at a coarse grain both at the candidate angle and
square to the world, and the candidate is kept only if it gives fewer
bricks for the same closeness of fit. Otherwise the mesh is fitted as
today. The user can always turn the grid by hand afterwards with the
rings, as now.

### What changes

- In the core, a function that takes a mesh and returns the candidate
  angle, and the coarse comparison.
- In the editor, an **Align the grid with the mesh** tick on the Imported
  form, on by default, and the chosen angle written to the form's
  `Spec::grid` as if the user had turned the grid.
- In the MCP, the same choice on the import action, and the angle used in
  its reply.

### Tests

- A box mesh turned by 10 degrees about the upright is fitted with as many
  bricks as the box square to the world, within a few per cent.
- A sphere mesh keeps the world's grid (no angle pays).
- The angle found for a turned box is the angle it was turned by, within
  half a degree.

## Stage 2. Several grids

### What it adds

A mesh whose parts stand at different angles, such as a house with a wing
at 30 degrees or a figure with an arm held out at a slant, gets a grid for
each part. Each part is fitted on its own grid, and bricks of different
grids may overlap in the game, as the user noted.

### How the parts are found

The method extends stage 1 from one frame to several. Straub and
colleagues model a scene's surface directions as a mixture of Manhattan
frames and find how many there are and which surface belongs to which
([Straub et al. 2014](https://doi.org/10.1109/CVPR.2014.488)). Here the
triangles of the mesh are grouped by which frame their direction fits and
by being connected to each other, so that a part is one piece of the
mesh at one angle.

### Seams

The hard part is where two parts on different grids meet at an angle.
Overlap is allowed, but a gap is not: each part is fitted a little past
the seam, so that its bricks reach into the other part's space and the two
overlap rather than leave a crack. How far past is a matter for pictures.

### When to split

A part is split off only where its own grid saves a clear share of the
bricks, about a fifth or more, measured by the same coarse comparison as
stage 1. Small parts stay on the main grid, because every extra grid is a
seam and an object in the game.

### What it depends on

A form today builds all its bricks on one grid. Stage 2 needs a form whose
bricks lie on several grids, each with its own angle and origin, through
the renderer, the picture tools, the exporter and the joins between forms.
Glass Mode 2 (panes and pole bars on grids of their own, glass.md) needs
the same change, so it is designed once, for glass first, and stage 2
uses it.

### Risks to check in the game

- How many frozen brick grids a build or a server tolerates.
- Whether bricks on overlapping grids show any flicker where their faces
  coincide.
- How players collide with frozen grids.
