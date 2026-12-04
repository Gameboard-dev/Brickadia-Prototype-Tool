# How a form becomes bricks

Brickloft takes a smooth form, such as an arch, a dome or a ring, and chooses the
Brickadia microbricks that build it. This page explains how, for a reader
who knows what a brick and a grid are.

- [1. The problem](#1-the-problem)
- [2. The grid and the bricks](#2-the-grid-and-the-bricks)
- [3. From a form to bricks: the pipeline](#3-from-a-form-to-bricks-the-pipeline)
- [4. Curves](#4-curves)
- [5. Solids as distance functions](#5-solids-as-distance-functions)
- [6. What is being minimised](#6-what-is-being-minimised)
- [7. The fitters](#7-the-fitters)
- [8. Changing a form: mirror, turning, grids](#8-changing-a-form-mirror-turning-grids)
- [9. Closest fit](#9-closest-fit)
- [10. Measuring the result](#10-measuring-the-result)
- [11. Symmetry](#11-symmetry)
- [12. Limits](#12-limits)

## 1. The problem

A form, such as an arch, a sphere or a torus, is a smooth solid. Bricks are
boxes and wedges whose corners sit on a grid. The program has to choose
bricks that come as close to the form as bricks can, and that show a slope
wherever the form slopes, instead of the treads and risers of a staircase.
Where the form is its own mirror image, the bricks should be too. There
should also be few of them, because every brick costs the player time and
the game memory.

These four aims pull against each other, and the clearest case is closeness
against slopes. Picture the side of a hill drawn in bricks. One way is a
staircase of cubes; another is a row of wedges laid end to end.

```
  a staircase of cubes          one long ramp
          ##                              /
        ####                           /##
      ######                        /#####
    ########                     /########
```

<img src="images/slopes-and-steps.png" width="700" alt="The same arch built twice: on the left with sloped bricks that meet end to end, on the right with cubes alone, as a staircase">

The same arch fitted with sloped bricks, on the left, and with cubes alone,
on the right.

Both can hold the same amount of material, so a measure of volume alone
cannot tell them apart. Worse, the fit that is closest by volume is usually
a staircase, because many small bricks can follow a curve a little more
tightly than a few long wedges. Brickloft therefore gives up a little closeness
to get slopes that meet end to end, and it measures closeness and slopes
separately so that the trade can be seen.

## 2. The grid and the bricks

### The grid

The smallest microbrick is a cube one fifth of a stud on each side. The
game measures positions in units, and this cube is 2 units on a side. Brickloft
calls this cube a **cell**, and every length in Brickloft is counted in cells.

A brick's position in the game must be a whole number of units, which is a
half cell. So before anything is computed, every point, radius and
thickness of a form is rounded to the nearest half cell (`Spec::snapped` in
[core/src/spec.rs](../core/src/spec.rs)). A form
placed between units could only be approximated by bricks that are all
slightly off it, and the error would drift in and out along a curve. On the
half-cell grid, a form's straight edges and its symmetries line up with the
bricks', and those parts come out exact.

Cells are numbered by three whole numbers. Cell $`(i, j, k)`$ is the cube
$`[i, i+1] \times [j, j+1] \times [k, k+1]`$, which means the cube whose
$`x`$ runs from $`i`$ to $`i+1`$, whose $`y`$ runs from $`j`$ to $`j+1`$,
and whose $`z`$ runs from $`k`$ to $`k+1`$. The corners of cells, the points
whose coordinates are all whole numbers, are called **lattice points**. The
middles of cells are the points whose coordinates all end in a half.

### The nine brick shapes

A brick is a **box** that is a whole number of cells long in each direction,
filled with one of nine **shapes**. Every shape is one of the game's own
microbricks ([core/src/shapes.rs](../core/src/shapes.rs),
the enum `Kind`). To describe a shape, take its box as the unit cube, where
$`x`$, $`y`$ and $`z`$ each run from 0 to 1. The column "Solid" gives the
rule a point of that cube must meet to be inside the shape. Each picture shows
the shape in yellow inside the outline of its box. The ramp is drawn lying
down, with $`z`$ in place of $`y`$ in its rule, so that its slope faces up. The pictures are drawn
from the mesh the editor itself displays, by
[editor/examples/shape_pictures.rs](../editor/examples/shape_pictures.rs).

| | Shape | Game brick | Solid | Corners held | Share of box | Poses |
|---|---|---|---|---|---|---|
| <img src="images/cube.png" width="72" alt="Cube"> | Cube | Micro-Brick | all of it | 8 | 1 | 1 |
| <img src="images/ramp.png" width="72" alt="Ramp"> | Ramp | Micro-Wedge | $`x + y \le 1`$ | 6 | 1/2 | 12 |
| <img src="images/tetrahedron.png" width="72" alt="Tetrahedron"> | Tetrahedron | Micro-Wedge Triangle Corner | $`x + y + z \le 1`$ | 4 | 1/6 | 8 |
| <img src="images/cut-cube.png" width="72" alt="Cut cube"> | Cut cube | Micro-Wedge Outer Corner | $`x + y + z \le 2`$ | 7 | 5/6 | 8 |
| <img src="images/hip.png" width="72" alt="Hip"> | Hip | Micro-Wedge Corner | $`\max(x, y) \le 1 - z`$ | 5 | 1/3 | 24 |
| <img src="images/inner-corner.png" width="72" alt="Inner corner"> | Inner corner | Micro-Wedge Inner Corner | $`\min(x, y) + z \le 1`$ | 7 | 2/3 | 24 |
| <img src="images/half-outer-corner.png" width="72" alt="Half outer corner"> | Half outer corner | Micro-Wedge 1/2 Outer Corner | $`x + y \le 1,\ z \le x + y`$ | 5 | 1/3 | 24 |
| <img src="images/half-inner-corner.png" width="72" alt="Half inner corner"> | Half inner corner | Micro-Wedge 1/2 Inner Corner | $`x + y \le 1,\ z \le y`$ | 4 | 1/6 | 12 |
| <img src="images/half-inner-corner-inv.png" width="72" alt="Half inner corner, mirrored"> | its mirror image | Micro-Wedge 1/2 Inner Corner Inv. | $`x + y \le 1,\ z \le x`$ | 4 | 1/6 | 12 |

Each rule is a test on the point's coordinates. The ramp's rule $`x + y \le 1`$
says that a point is inside when its distance from one side plus its
distance from the next side is at most one box width. That cuts the box in
half along a diagonal plane, which is a wedge. The tetrahedron's rule adds a
third distance, so only the corner near the origin passes: a small
three-sided pyramid with a sixth of the box. The hip is a quarter of a
square pyramid. It is the piece at the corner of a hipped roof, where two
slopes meet along a ridge, and its rule says the point must be under both
slopes.

"Poses" is the number of different ways the shape can sit in its box when
the box is turned in any of the 24 ways a cube can be turned. A cube looks
the same every way, so it has one pose. A ramp has 12 because its sloped
face can face any of the cube's 12 edges. Across all nine shapes there are
125 poses.

### A shape is a set of corners

The program describes a shape by which of its box's eight corners it
touches. Every shape except one is exactly the **convex hull** of the
corners it holds. The convex hull of some points is the solid you get by
stretching shrink-wrap around them: the smallest solid with no dents that
contains them all. So once you know which corners a shape holds, you know
the whole shape.

Eight corners, each either held or not, fit in one 8-bit number. Think of a
row of eight switches, one per corner, each on or off. This number is the
shape's **corner mask**. Corner $`(x, y, z)`$, where each of $`x, y, z`$ is
0 or 1, is switch number $`x + 2y + 4z`$. For example, the tetrahedron at
the origin holds corners 0, 1, 2 and 4, which are $`(0,0,0)`$, $`(1,0,0)`$,
$`(0,1,0)`$ and $`(0,0,1)`$. Switches 0, 1, 2 and 4 on give the binary
number 00010111, which is 0x17 in the hexadecimal notation programmers use.
These are the first lines of `Kind::canonical` in `shapes.rs`:

```rust
        match self {
            Kind::Cube => 0xff,
            Kind::Ramp => 0x77, // missing the edge x=1,y=1: solid where x + y <= 1
            Kind::Tet => 0x17,  // corner 0 and its neighbours: x + y + z <= 1
            Kind::Cut => 0x7f,  // missing corner 7: x + y + z <= 2
```

The cube has every switch on (0xff). The ramp lacks corners 3 and 7, which
are $`(1,1,0)`$ and $`(1,1,1)`$, the two ends of one edge.

Stretching a box to any size stretches its shape with it, and the corner
mask does not change, so one mask describes a ramp one cell long or twenty.
Turning or mirroring a brick moves its corners to other corners, so the
program turns or mirrors a brick by reordering the eight switches, without
any geometry. The program can tell a shape from its mask with one table
lookup (`shape_info` in `shapes.rs`), and a mask that is no shape at all is
caught the same way. Two bricks whose boxes share a face, and whose masks
agree on that face's four corners, meet exactly, with no gap and no
overlap. The fitters therefore only have to get the corners right, and the
faces between bricks follow.

To test whether a point is inside a shape, the program measures the point's
distance from a special corner of the shape (the tetrahedron's right-angle
corner, the cut cube's missing corner) and applies the shape's rule. This is
part of `inside_shape` in `shapes.rs`; `a`, `b` and `d` are the point's
three coordinates measured from that corner:

```rust
    let c = info.corner;
    let a = if c & 1 != 0 { 1.0 - u } else { u };
    let b = if c & 2 != 0 { 1.0 - v } else { v };
    let d = if c & 4 != 0 { 1.0 - w } else { w };
    // ...
    match info.kind {
        Kind::Cube => true,
        Kind::Tet => a + b + d < 1.0,
        Kind::Cut => a + b + d > 1.0,
```

The tests are strict (`<` and `>`), so a point lying exactly on a sloped
face counts as outside. A regular grid of samples puts many samples exactly
on a 45° face, so this rule decides how much of a ramp the measurement of
section 10 counts.

### The inner corner

<img src="images/inner-corner.png" width="160" alt="The inner corner in its box">

The inner corner is the one shape that is not the convex hull of its
corners. It is a box with a hip taken out of it: a valley where two slopes
meet in an inside corner, as in the corner of a room under a sloping roof.
It touches seven corners, the same seven a cut cube touches, so the corners
alone cannot tell the two apart. Its corner mask is therefore written
differently. It is the three corners that the missing hip does not touch.
No other shape has a mask of only three corners, so the mask is still
unique. Turning or mirroring still works by moving the switches, because the
missing hip turns with the brick. Only code that reads a mask as "these
corners are solid" has to check for this case first (`corners` in
`shapes.rs`).

### How the shapes fit together

Several pairs of shapes fill a box exactly between them. A tetrahedron and a cut cube fill a box between them, split by the
plane $`x + y + z = \text{const}`$, a plane tilted equally towards all three
axes. A plane tilted on all three axes therefore passes through the grid
cutting alternate layers of cells into tetrahedra and cut cubes. A ramp and
the ramp facing it fill a box. So do a hip and an inner corner. Two half
inner corners make a hip, and a ramp standing upright plus a half outer
corner make a cut cube. When a fitter takes one shape out of a box, it can often name
the brick that fills the rest (`rest_of_box` in
[core/src/fit_round.rs](../core/src/fit_round.rs)).

### Naming a brick for the game

The game does not know about corner masks. It names a brick by its asset
(which of the nine bricks), its size, and one of 24 orientations. The
module [core/src/orient.rs](../core/src/orient.rs) (`Solver::place`)
translates. For each corner mask it finds the orientation that turns the
game's unturned brick into that pose, preferring orientations that keep the
brick upright, and reorders the box's three sizes to match the turn. The
game's assets are the same nine shapes in their unturned pose, so every one
of the 125 poses can be reached.

### Bricks that are not corner masks

The pole, the round and octagonal bricks and the two rounded microbricks
are not the hull of any corners of their box. No fitter lays them. A
design that knows a part is round, such as a table leg or a stool's seat,
asks for one by name ([core/src/special.rs](../core/src/special.rs)).

#### How a brick carries one

A brick (`CellBrick`) has a byte beside its
mask, `special`. It is zero for every fitted brick. Otherwise it says
which piece the brick is and which of the game's 24 orientations turns
it, as `1 + piece * 24 + orientation`. The brick's mask is then the full
cube and its box is the piece's box. The byte fills what was padding, so
a brick is still 28 bytes.

The first design kept these bricks in a second list beside each build's
bricks. It was set aside because every pipeline that carries bricks would
then carry two lists in step: colour, joins, the exporter, copy and paste,
reports and the renderer. One that forgot the second list would drop the
round bricks without a word. With one list they go wherever bricks go.
Every list kept in step with the bricks (a form's colour numbers, a
lamp's light) stays in step. Code that knows nothing of them sees a box,
which is the brick's honest bound for overlaps and for the game's refusal
of two boxes that share room. Code that cuts bricks builds the pieces as
plain cubes, so a pole cut by a join becomes cubes and never a short
piece that still calls itself a pole. Builds of corner-mask bricks are
unchanged: six of them are pinned by a digest of every brick
([core/tests/pinned.rs](../core/tests/pinned.rs)).

#### The shapes

Each piece is a shape in its own unit box:

| Piece | Shape in its own frame |
|---|---|
| Pole, round brick | an ellipse across x and y, pushed along z |
| Octagonal brick | a regular octagon with its flats on the box's sides, pushed along z |
| Octagonal elbow | an arm out through the low z face and one through the high y face, meeting at a mitre |
| Octagonal T | a run along z and a branch out through the high y face |
| Converter | the octagon at its foot widening to the whole square at its top |
| Rounded half | half an ellipse, flat on the low x face, reaching the high x face |
| Rounded corner | a quarter of an ellipse about the low x, low y edge |

The pole's and the rounded microbricks' shapes are the game's. The fixed
bricks carry no size to tell their shape by, and the elbow's and T's
arms, and which end of the converter is the octagon, are inferred from
the user's prefab of them; each is one line of `Profile::inside` to
change.

#### Turning and mirroring

A form turned by an orientation turns each
piece's orientation with it (`shapes::compose`). Every piece has a plane
of symmetry, so its mirror image is the same piece turned. The
orientation that gives the mirror image is found once for each piece and
axis, by comparing which of 729 points of the box are inside.

#### Size and asset

The size in the piece's own frame is the box's sizes
permuted back by the orientation, as `Solver::place` does for a
microbrick. A fixed brick is written only at its own size; `brdb`'s list
of the game's half-extents gives the sizes, and a test checks them.

#### Which brick when both fit

For an upright round part whose size is
exactly a fixed round brick's, `special::round_for` chooses. A post, leg
or stem is a pole at any length, so that a post is one brick all along. A
seat, foot or top is the fixed brick where one is exactly its size.

#### Volume and distance

A piece fills a fixed share of its box: π/4 for
a cylinder, a half and a corner; $`2(\sqrt{2}-1)`$ for an octagonal rod
and the elbow; $`1 - (2-\sqrt{2})^2/6`$ for the converter; the T's is
summed once. Its distance function (`Special::distance`) has an exact
sign and is never more than the true distance. A flat face's distance is
exact. An ellipse's value is multiplied by its lesser radius. A shape of
several parts takes the nearest part. A join or a measure of the piece
therefore sees its true shape.

#### Drawing

Each piece in each of the ways it can lie is one *look*: 78 for the
pieces above, 120 for the composed plates and their parts, and 198 for
the studded bricks and their parts (a box part is told apart by the side
it meets the rest of its brick on, which has no line). A look with no
curve is drawn at one level of detail only, so the editor makes fewer
meshes a set than before the studded bricks came, though it has twice the
shapes. A round brick's two ends carry different stud marks, so a 2x2
round brick upside down is a look of its own, though its shape is the
same cylinder. A curve is drawn at 16, 24 or 32 sides to the whole circle by
its radius, as the game draws a pole. The editor's mesh of a look is
built from convex parts, each a prism of its section cut by flat planes.
Faces two parts share are left out. A line is drawn along an edge where
two faces meet at more than 30 degrees: round each end of a pole, but not
down its sides.

The ends of the round bricks and plates, 1x1 and 2x2, carry the game's
stud marks, drawn by the brick shader
([brick.frag](../editor/src/shaders/brick.frag)) as a pattern, with no
picture file. Each vertex of an end's faces carries which mark it has
and where it lies across the end, in studs, in the piece's own frame; the
shader takes the fraction of that for the place within one stud's square.
A top's square is raised: its middle 40% is flat, and its four sides are
lit as if sloping down towards the square's edge. An underside's middle
40% is a dark inlet, edged by a thin bevel sloping in. Every other face
carries no mark, and its pixels are drawn as before.

The form being edited carries a vertex's mark and place in an attribute
of its own. The other forms are drawn with three-d's instanced mesh,
which takes no attribute of ours, so there the mark and the first place
across ride in the second texture coordinate and the second place in the
vertex colour's alpha (`ShapeMesh::packed` in
[mesh.rs](../editor/src/mesh.rs)). A look with no marks keeps the mesh
it had before marks existed. The edges of the squares are smoothed over
a pixel, and a mark fades out where a stud is under four pixels across,
gone at two.

#### The studded bricks

The studded brick, the ramp and the ramp's inner corner are resized by
studs and plates, and their marks go with their size: a plate 8 studs
long has 8 studs along it. A mesh in the editor is of a unit box,
stretched to each brick, so a stud count cannot be in the mesh. Each
vertex of a studded face carries instead which mark it has, the world
axis the face looks along, and where the vertex is across the unit box
along the next two axes (0 or 1 at a box's corners). What draws the
brick multiplies those by the box's size in studs:

- for the form being edited, its vertex shader
  ([brick.vert](../editor/src/shaders/brick.vert)), from each brick's
  size, which it is given;
- for the other forms, three-d's instanced mesh, which knows nothing of
  studs. The first count rides in each brick's texture transform, which
  multiplies the texture coordinate, and the second in its colour's
  alpha, which multiplies the vertex alpha (0 or 1), as studs out of
  255. The mark itself rides in the tens of the rim's coordinate, which
  is 0 to 1.

So a box of more than 255 studs along a side is drawn as boxes of 255,
with a line between them; the game's longest brick is 800 studs. The
fragment shader then draws one stud's mark for each stud across the face,
as for the round bricks. A ramp's slope carries a speckle, as the game's
does: a flat decal of tiny light and dark specks. Its grain is three
squares to a microbrick each way, two squares in five holding a speck at
a place of its own, so that the specks scatter and do not form a grid. It
is laid out from the pixel's place in the world along the slope and
across it, so it holds still as the camera moves and runs on from one
ramp to the next; a speck's place is not compared by eye with the brick's
edge as a stud's is. It fades out as a grain square nears a pixel, so
that a far slope is its plain colour and not a moire.

A ramp is not one shape stretched. Its flat is a stud deep and its lip a
microbrick tall at every size, and the slope takes the rest of its length
and height. At its least size, 2 studs long and a plate tall, it is drawn
whole. At any other it is drawn in three parts that each do stretch: the
flat as a studded box, the lip as a box with inlets under it, and the
slope as a wedge. The inner corner is drawn as two flats, the lip and a
valley of two slopes meeting on the diagonal. The planes the parts meet
on are seams, drawn without lines, as a composed plate's are below.

#### The composed plates

The round and square dining plates and the thin lattice are composed by
the game from parts as they are resized. Their shapes and numbers are in
[plates.rs](../core/src/plates.rs), measured from the user's screenshots
by a program.

A dining plate is a section turned about its middle: a polygon of how far
out (a share of the half-width) against how high (a share of its 2
cells). Its floor is at 0.45 of the height, out to 0.59 of the half-width
on the round plate and 0.56 on the square; its wall rises to a flat rim at
0.86 and 0.93; its outer side slopes in to 0.91 at 0.55 of the height on
the round plate and runs straight down to 0.62 on the square; and its
underside slopes in to a foot 0.55 and 0.45 across. The round plate is
turned along circles, the square along squares, so that the square's
wall meets itself at a mitre on each diagonal.

The lattice holds, in each stud, a square turned 45 degrees out to 0.67
of a stud from its middle (as $`|x| + |y|`$), cut by the stud's sides into
ends 0.34 wide, less a hole of the same shape out to 0.3. It fills 0.60
of the stud, as the screenshot does.

Resized, a dining plate keeps a stud at each corner and stretches what is
between: the corners are quarters of the dish, the sides between them its
section pushed along, and the middle its floor. A side one stud long gives
each of its two corners half. The lattice is a ring to a stud. Each part
is a look of its own, turned as its place in the plate and the plate's
turn say (`special::each_drawn`); at 1x1 and 2x2 a dining plate, and at
2x2 the lattice, is one look, the whole. The planes where two parts meet
are inside the plate: no line is drawn along them, so the floor and rim
run on unbroken (`mesh/plates.rs`). The parts' meshes are each closed, and
a test checks that the parts of a plate at several sizes and turns make
one closed surface and its true shape.

### Placed bricks

The Bricks form is the one form with nothing to fit: it is a list of game
bricks, each an asset, one of the 24 orientations, a size in its own frame
in cells, and the low corner of its box in units, two to a cell
([core/src/bricks.rs](../core/src/bricks.rs)). Its build is those bricks,
in that order, each drawn as the editor draws that asset. It is written to
the game from the list itself, each brick as the asset, size and turn it
holds. Finding a brick for each box, as fitted forms are written, would
not do: a microbrick cube is the same box at all 24 turns, and a prefab
pasted and copied back has to be the same bricks.

#### The overlap rule

Two bricks on one grid may not share room, because the game refuses a
brick whose box overlaps another's. Each placement, move, resize and turn
is tried on a copy of the bricks it changes, and kept only if none of them
meets a box in its way. The boxes in the way are the form's other bricks
and every brick of every other form on the same grid. Boxes meet when
their extents overlap along all three axes; boxes that only touch do not
meet. They are compared in game units, two to a cell, because a placed
brick stands on whole units and two forms may stand an odd unit apart. A
brick half a cell into another, $`[0, 4)`$ and $`[3, 7)`$ along x in
units, meets it; one half a cell along it and against its side,
$`[0, 4)`$ and $`[4, 8)`$, does not. Each other form is passed over by
its bounding box first, so a large lawn beside the bricks costs one test
until a brick comes near it. Bricks on different grids are never compared.

A drag that would overlap is not refused but stopped: the bricks come to
rest at the nearest free place out from the face they were dropped on, or
up, or to a side, as a form stacked with Ctrl does. A turn is refused,
since there is no nearer turn to stop at. MCP refuses any change that
would overlap, and says why.

#### Legal sizes

Each asset has one of two size rules:

- a fixed size, for a basic brick: it is never resized;
- a least size and a step along each of its own three axes: any size from
  the least, in whole steps, up to 4000 microbricks, the longest brick the
  game takes. A step of 0 is an axis the brick is not resized along.

| Asset | Least | Step |
|---|---|---|
| The nine microbrick shapes | 1, 1, 1 | 1, 1, 1 |
| Pole | 1, 1, 1 | 1, 1, 1, its two widths apart |
| Rounded half microbrick | 1, 2, 1 | 1, 1, 1 |
| Rounded corner microbrick | 1, 1, 1 | 1, 1, 1 |
| Square plate, round plate | 5, 5, 2 | 5, 5, 0 |
| Thin lattice | 5, 5, 1 | 5, 5, 0 |
| Tile, smooth tile | 5, 5, 2 | 5, 5, 2 |

The microbrick shapes, the pole and the two rounded microbricks follow the
game's own rules. A wedge's slope is resized like any other axis. The
plates and the lattice are resized across both ways and never in
thickness, as the user found in the game; their step of a stud is
inferred, as are the tiles' steps. A brick picked alone has a dot on each
side whose own axis there has a step, so a basic brick shows none. A
side is dragged in whole steps, and a size the rule refuses or an overlap
stops it at the last size allowed.

#### Positions in units

The game places a brick by its middle, in units, two to a cell. On the
editor's grid a brick whose low corner is at $`\mathrm{low}`$ units and
whose extent is $`\mathrm{ext}`$ cells has its middle at
$`\mathrm{low} + \mathrm{ext} - 1`$ units, so a pasted brick's low corner
is $`\mathrm{pos} - \mathrm{ext} + 1`$, exactly. A placed brick stands on
whole units and is moved a unit at a time, by its arrows and by a drag;
its size stays in cells, in its asset's steps. Held in cells, a brick of
odd width could not be centred on one of even width, a microbrick on two
or a 1x1 round brick (5 cells) on a 2x2 plate (10), and a pasted prefab
whose bricks stood a unit off one another was split into a Bricks form
for each of up to eight parities. It is now one form (the user,
2026-11-18).

Everything else the editor draws and fits is on whole cells, so a placed
brick a unit off its form's cells is built on the cell below and drawn,
picked and outlined that unit further along. A form moved up to a Bricks
form is tested against its bricks gathered by parity, each lot at its
form's place and that unit more, so that every box is where it stands;
and a Bricks form is left out of the union that joins forms, since it
joins nothing.

#### Where a dropped brick lands

A brick dropped from the palette goes against the face the pointer is
on, at that face's unit. Across the face, along each of the two axes,
its middle goes to the unit nearest the pointer. Where it lands on a
brick, three middles line it up with that brick: centred on it, and flush
with its low or its high side. If one of them is within a microbrick (2
units) of the pointer, the brick takes the nearest of them, centred where
two are as near. A brick's middle is always a whole unit, its extent in
units being even, so centred is always a place it can stand.

The unit nearest the pointer alone would centre a 1x1 round brick on a
2x2 plate only with the pointer within a quarter of a microbrick of the
plate's middle; the pull widens that to a microbrick each way, and the
flush places are what a brick set at the edge of another is usually
meant to be. Further out than that, the brick lands where it is aimed.

## 3. From a form to bricks: the pipeline

Every form passes through the same stages, from the settings the player
chose to the finished bricks. The main function is `build` in
[core/src/spec.rs](../core/src/spec.rs).

```mermaid
flowchart TD
    A[Spec: form, points, sizes, options] --> B[Snap to the half-cell grid]
    B --> B2[Shrink by the brick size]
    B2 --> C[Curve: flatten to a polyline]
    C --> D[Mirror]
    D --> E[Solid: a distance function,<br/>plus a layout the fitter can use]
    E --> F{Which fitter?}
    F -->|flat band, filled outline or cube| G[Outline fitter]
    F -->|sphere, ellipsoid, dome| H[Index-sum layout]
    F -->|pyramid| I[Pyramid layout]
    F -->|furniture| I2[Laid out board by board]
    F -->|round tube lying flat| J[Pipe]
    F -->|profile spun about an axis| K[Stacked rings]
    F -->|anything else| M[Cell by cell]
    G --> N[Bricks]
    H --> N
    I --> N
    I2 --> N
    I3 --> N
    J --> N
    K --> N
    M --> N
    N --> O[Measure against the distance function]
    O --> P[Flip, scale back up, quarter turns]
    P --> Q[Bricks, discrepancy, the curve to draw]
```

For every form the program computes a **distance function**, a precise
description of the solid that can be asked about any point (section 5). It
also computes a **layout**, which is whatever structure the right fitter
needs: an outline in two dimensions, a list of cut positions, or a profile.
The bricks are made from the layout. The distance function is used
afterwards to measure them, so the measurement does not depend on which
fitter made the bricks, and no fitter measures its own work.

Some forms cannot be laid out. A sphere whose centre is off the half-cell
grid, or a hollow shell whose wall is too thin for its layout, are
examples. Those forms fall through to the cell-by-cell fitter, which needs
only the distance function and works for any solid at all. It is the safety
net, and it is also the roughest method, which is why each common form has a
fitter of its own.

## 4. Curves

Arches, circles, splines and Bézier curves all start as a curve, and every
curve is turned into a **polyline**: a chain of short straight segments
([core/src/curves.rs](../core/src/curves.rs), `flatten`). The segments are
made short enough that the chain never strays more than 0.02 of a cell from
the true curve, which is far below anything a brick can show. The program
splits each piece in half, and keeps splitting, until the middle of the
true curve is within that distance of the middle of the straight segment.
Everything after this point works on polylines. As a result, adding a new
kind of curve never touches a fitter.

### Circle through three points

An arch with a third point added becomes the circular arc through all three
points. To find that circle's centre, write $`a = P_1 - P_0`$ and
$`b = P_2 - P_0`$ for the two arrows from the first point to the others, and
$`n = a \times b`$ for their cross product, which is an arrow standing
square to the plane of the three points. The centre is

```math
c = P_0 + \frac{\lvert a\rvert^2\,(b \times n) + \lvert b\rvert^2\,(n \times a)}{2\,\lvert n\rvert^2}
```

Here $`\lvert a\rvert`$ is the length of the arrow $`a`$. In words, the
centre is the first point moved by a blend of two directions lying in the
plane, each weighted by the squared length of the other arrow, so that the
result is the same distance from all three points. `circle3` in `curves.rs`
has it as one line:

```rust
    let center =
        p0 + (b.cross(n) * a.length_squared() + n.cross(a) * b.length_squared()) / (2.0 * n2);
```

Three points in a straight line have $`n = 0`$, since two arrows in the same
line have no plane between them. No circle passes through them, and the
program says so instead of dividing by zero.

### Arches

A round arch is given by its two feet a span $`L`$ apart and its rise
$`s`$, the height of its crown above the feet. The circular arc through the
feet and the crown has radius

```math
R = \frac{L^2/4 + s^2}{2s}
```

This comes from a right-angled triangle formed by the centre, one foot and
the point under the crown. As a check, a span of 16 with a rise of 8 gives
$`R = (64 + 64)/16 = 8`$, a semicircle, and in general the arch is a
semicircle when $`s = L/2`$. A lower rise of 4 on the same span gives
$`R = (64 + 16)/8 = 10`$, a flatter arc of a larger circle.

The other arch kinds are formulas between the same feet (`arch` in
`curves.rs`). A pointed arch is two arcs meeting at a point at the top,
each centred on the line between the feet. A triangular arch is two straight
sides. An elliptical arch is half an ellipse. A conic arch is the
three-point Bézier curve (see [Bézier](#bézier) below), from one foot to the
other and pulled towards a control point between them, with the weight of
the middle point as its one setting. At weight 1 it is a parabola, and with
no control given (as an arch with two feet alone has) it is the parabola
$`z = s\,(1 - (2x/L)^2)`$, where $`x`$ is the distance from the middle: its
control is then $`2s`$ above the middle of the feet, since a three-point
Bézier crowns at $`w H / (1 + w)`$ of its control's height $`H`$. This was
the Parabolic type until 2026-11-18, when the conic took its place in the
list. Under weight 1 the conic is part of an ellipse, and over 1 part of a
hyperbola whose sides straighten towards a triangle; with the control where
the feet's tangents meet and the weight the cosine of half the arc's angle,
it is an exact arc of a circle. A high weight sharpens the crown but also
straightens the sides, so it cannot make a Gothic point, which is two arcs:
the Pointed type. A
catenary arch is the shape of a hanging chain turned upside down,
$`z = s - a\,(\cosh(x/a) - 1)`$. The number $`a`$ sets how sharply the chain
curves, and no formula gives it directly from the rise, so the program finds
it by repeated halving. It tries a value, checks whether that arch is too
tall or too short, and narrows the range, 200 times.

### Spline

A spline is a smooth curve through any number of points. Brickloft uses a
centripetal Catmull-Rom spline (`catmull_rom` in `curves.rs`). It passes
through every point, and between two points it bends according to the
points on either side. The word "centripetal" refers to how the curve's
progress is spaced between points. The spacing grows with the square root
of the distance between neighbouring points, $`\lvert P_{i+1} - P_i\rvert^{1/2}`$.
This spacing is the one choice known never to make a cusp (a sharp point) or
a small loop between two points, which the other common spacings can do when
points are unevenly spread.

### Bézier

A spline in its Bézier mode (the Spline form's **Curve** set to Bézier;
saved as `form = spline pulled`) is a Bézier curve, which does not pass
through its points. Each point pulls the curve
towards itself, and the curve passes near them as a blend. Brickloft uses the
rational form, with a weight $`w_i`$ for each point $`P_i`$
(`rational_bezier` in `curves.rs`):

```math
C(t) = \frac{\sum_i w_i\,B_i(t)\,P_i}{\sum_i w_i\,B_i(t)}
```

As $`t`$ runs from 0 to 1, $`C(t)`$ traces the curve. The $`B_i(t)`$ are the
Bernstein polynomials, a standard set of blending amounts that are never
negative and always add up to one, so the curve is a weighted average of
the points. Each point's share is multiplied by its weight, and the bottom
line divides by the total so that the shares still add up to one. A larger
weight therefore pulls the curve closer to its point.

With weights, a Bézier curve can draw an exact circular arc. With three
points, the middle weight decides what kind of curve comes out. Below 1 it
is part of an ellipse, exactly 1 is a parabola, above 1 a hyperbola, and
$`\cos(\theta/2)`$ gives an exact circular arc of angle $`\theta`$. For
example, a quarter circle has $`\theta = 90^\circ`$, so the middle weight is
$`\cos 45^\circ \approx 0.707`$. A Bézier curve without weights cannot draw a
circle exactly, only approximately.

## 5. Solids as distance functions

### What a distance function is

A fitter needs to ask one question many millions of times: is this point
inside the form? Brickloft answers it with a **distance function**
([core/src/sdf.rs](../core/src/sdf.rs), the enum `Field`). It is a rule
$`f(p)`$ that takes a point $`p`$ and gives one number. The number is
negative inside the form and positive outside, and near the surface it
equals the distance to the surface, in cells. At the surface it is zero.

The numbers work like heights on a contour map that has the form's surface
as sea level. A point under the sea has a negative height and a point on land a positive
one, and the height tells you how far you are from the shore. For a sphere
of radius 10 centred at the origin, $`f(p)`$ is the point's distance from
the centre minus 10: a point 3 from the centre gives $`-7`$ (inside, 7 cells
from the surface), and a point 12 from the centre gives $`2`$ (outside, 2
cells away).

### The solids

The forms are built from five basic solids, each with a short rule for
$`f`$.

| Solid | $`f(p)`$ |
|---|---|
| Round tube of radius $`r`$ along a curve | $`\mathrm{dist}(p, \text{curve}) - r`$ |
| Flat band along a curve in a plane | $`\max\big(\mathrm{dist}_{\text{in plane}} - \tfrac{t}{2},\ \lvert\text{height above plane}\rvert - \tfrac{d}{2}\big)`$ |
| Ellipsoid with radii $`r_x, r_y, r_z`$ | $`\big(\sqrt{\sum (p_k/r_k)^2} - 1\big)\cdot \min_k r_k`$ |
| Outline spun about an upright axis | the outline's 2D function at $`\big(\sqrt{x^2+y^2},\ z\big)`$ |
| Pyramid | the largest of the distances out of its four slopes, its base and its top |

A round tube is every
point within $`r`$ of its curve, so the function is the distance to the
curve less $`r`$. A point is inside a flat band of width $`t`$ and depth
$`d`$ only if it is both within $`t/2`$ of the curve in its plane and within
$`d/2`$ of that plane. The larger of the two numbers is negative only when both are,
so taking the maximum means "inside both". For an ellipsoid, $`p_k/r_k`$
measures each coordinate in units of that axis's radius, and the square
root is 1 exactly on the surface. It is exact for a sphere and a close
estimate near the surface of any ellipsoid. A form spun about an upright
axis, such as a vase, is described by its outline in a half-plane: how far
out from the axis, and how high. Any point in space is answered by finding
its distance from the axis, $`\sqrt{x^2 + y^2}`$, and asking the outline. A
pyramid is inside all four of its slopes, above its base and below its top,
so again the largest of the six numbers decides.

### Combining solids

Solids combine by taking the smaller or larger of two numbers.

| Combination | $`f`$ |
|---|---|
| Both of $`A`$ and $`B`$ together | $`\min(f_A, f_B)`$ |
| $`A`$ cut to where $`B`$ is | $`\max(f_A, f_B)`$ |
| $`A`$ with $`B`$ taken out | $`\max(f_A, -f_B)`$ |

A point is in "both together" if it is in either, and the smaller number is
negative when either is. A point is in "$`A`$ cut to $`B`$" only if it is in
both, which is the larger number again. Taking $`B`$ out uses $`-f_B`$,
which turns $`B`$ inside out, because it is negative outside $`B`$. In
`Field::eval` in `sdf.rs` each combination is one line:

```rust
            Field::Either(a, b) => a.eval(p).min(b.eval(p)),
            // ...
            Field::Without(a, b) => a.eval(p).max(-b.eval(p)),
```

With these, a dome is an ellipsoid cut by a flat floor, a segment is an
ellipsoid cut between two heights, and a hollow shell is an ellipsoid with
a smaller one taken out. None of these needs its own case in the code.

### Why whole regions can be skipped

Every fitter relies on the fact that $`f`$ never claims the surface is
further away than it is. If $`f(p) = 5`$, there is certainly no surface
within 5 cells of $`p`$. That lets the fitters and the measurement test one
point in the middle of a large region and skip the whole region when the
number is large enough ([performance.md](performance.md) explains how much
time this saves). Operations that stretch space, such as squashing a round
tube into an oval, could break the
property, because stretching moves the surface further from where the
formula thinks it is. They therefore scale their result down by the largest
stretch they can cause, which keeps the number an underestimate.

## 6. What is being minimised

Write $`F`$ for the form and $`B`$ for the solid made by all the bricks
together. The **discrepancy** is the volume where they disagree:

```math
E = \mathrm{vol}(F \setminus B) + \mathrm{vol}(B \setminus F)
```

Read $`F \setminus B`$ as "the part of $`F`$ that is not in $`B`$". The
first term is material that should be there and is not, and the second is
material that is there and should not be. The program reports $`E`$ as a
share of the form's volume. For a flat form, the same idea is measured in
area.

Suppose the form fills exactly half of one cell, cut by a diagonal plane.
An empty cell then misses half a
cell of form, so $`E = 0.5`$. A cube adds half a cell too much, so
$`E = 0.5`$. The ramp that matches the cut has $`E = 0`$.

Each brick has its box to itself, because the game refuses bricks whose
boxes overlap (a crease of section 7.6 and a Canvas's cut cells, 7.14, are
the exceptions: two halves of one box). $`E`$
is then a sum over boxes, and each box can be judged on its own. That makes
the simplest case exactly solvable. If every brick is one cell, each cell
can hold nothing or one shape, the choices in different cells do not affect
each other, and trying every choice in every cell finds the true smallest
$`E`$ for one-cell bricks.

However, that best answer is a staircase wherever the surface is not at
45°, and its sloped bricks do not line up with one another. Each fitter
below therefore adds structure so that slopes are long and neighbouring
bricks share whole faces, and pays for it with a slightly larger $`E`$. For
a sphere of radius 12, the trade is 3 to 4% discrepancy with no stepped
faces, against 2 to 3% with a third of the surface stepped. The second
number is closer and looks worse, which is why the program measures the
surface separately (section 10).

## 7. The fitters

### 7.1 Cell by cell

The cell-by-cell fitter ([core/src/fit_volume.rs](../core/src/fit_volume.rs),
`fit_volume`) is the general method. It is used when no layout applies, and
it works for any solid that has a distance function. It classifies each
cell, chooses a shape for it, removes spikes, stretches ramps and merges
cubes, in that order.

<img src="images/cell-by-cell.png" width="700" alt="Close view of a thin hollow sphere fitted cell by cell: small triangles and ramps that do not line up from one cell to the next">

A hollow sphere with a wall 2 thick, fitted cell by cell. Each cell has the
brick that suits it best, and neighbouring slopes do not line up.

#### Classifying each cell

The program tests 64 points in each cell, a
$`4 \times 4 \times 4`$ grid of **samples**. Each sample is either inside
the form or not, which is one switch, so the 64 answers fit in one 64-bit
number, a row of 64 switches. This is `cell_bits`:

```rust
    let bits = (0..K * K * K).fold(0u64, |bits, s| {
        let p = DVec3::new(
            (s % K) as f64 + 0.5,
            (s / K % K) as f64 + 0.5,
            (s / (K * K)) as f64 + 0.5,
        ) / K as f64;
        // strictly inside, to agree with the planar fitter on samples
        // lying exactly on the surface
        bits | ((f(cell + p) < 0.0) as u64) << s
    });
```

`K` is 4. Sample number `s` sits at the middle of one of the 64 small cubes
the cell is divided into, and its switch is on when the distance function
is negative there.

#### Choosing a shape for each cell

Each candidate shape has its own 64-bit
number, worked out once: which samples it covers. The disagreement between
the cell and a candidate is the number of samples where the two rows of
switches differ, which a processor finds in two instructions. The
exclusive-or (written `^`) of two numbers has a switch on wherever the two
differ, and `count_ones` counts the switches that are on.

```rust
                            let mut scores = [(0u32, 0u32); 30];
                            for (score, (mask, pattern)) in scores.iter_mut().zip(patterns) {
                                *score =
                                    ((bits ^ pattern).count_ones(), (corners ^ mask).count_ones());
                            }
                            let (mask, pattern) =
                                patterns[least_unshared(&scores[..patterns.len()], 2)];
```

The cell gets the candidate that disagrees least. When two candidates
disagree equally, the second number decides, which is how many of the
cell's eight corners the candidate gets wrong. There are 30 candidates: nothing, a cube,
12 ramps, 8 tetrahedra and 8 cut cubes. Hips and the other newer shapes are
left out on purpose. They belong on a ridge or a valley that a layout
places, and offering them to every cell of a curved surface would nearly
double the work for a brick that suits almost none of them.

#### Removing spikes

Where a gently curving surface clips the corner of an
otherwise empty cell, the best brick for that cell by volume is a
tetrahedron, and it stands alone on the surface like a thorn. A tetrahedron
looks right only in an inside corner, with at least two of its three flat
faces against neighbouring bricks. So any tetrahedron with fewer than two
backed faces is removed (`drop_spikes`). The volume this leaves unbuilt is
at most a sixth of a cell. The check is repeated, up to four times, because
removing one spike can leave a neighbouring tetrahedron without its backing.

#### Stretching ramps

A one-cell ramp always slopes at 45°. A gentler surface,
such as the top of a dome, would therefore come out as a row of teeth, each
tooth the best brick for its own cell. One ramp two to six cells long and
one cell high (or one cell long and two to six high) follows such a slope
far better. A second pass (`stretch_ramps`) tries such ramps through every
cell the surface crosses and replaces the cells' bricks wherever a stretched
ramp disagrees less with the form than they did. The biggest improvements
are taken first. A stretched ramp may not reach into a cell the form does
not touch, because its thin end would poke through flat faces, such as the
underside of a dome's rim.

#### Merging

Cubes next to each other are then joined into larger boxes,
first along $`x`$, then the run along $`y`$, then the slab along $`z`$
(`merge`). Ramps of the same pose are joined end to end along their length,
up to the longest brick allowed. Merging changes the brick count and never
the shape, because two cubes side by side are exactly one longer box.

The result is the closest of all the methods by volume and the roughest to
look at, because no cell knows what its neighbours hold, so nothing makes
one cell's slope continue into the next.

### 7.2 Flat outlines

A flat band, a ring or a filled outline is a two-dimensional shape pushed
straight through the grid, like a biscuit cutter pushed through dough. So it
is fitted in two dimensions and then extended through the depth
([core/src/fit_planar.rs](../core/src/fit_planar.rs), `fit_planar`). In two
dimensions the bricks become flat **pieces**: rectangles, which become
cubes, and right-angled triangles, which become ramps standing through the
depth.

<img src="images/flat-outline.png" width="700" alt="A round arch seen face on: its curve is made of a few long triangles and rectangles">

This fitter is smooth because it fits an outline first and fills it
afterwards. The fitted outline is a polygon whose corners are lattice
points. Each side of the polygon is level, upright or sloped. A sloped side
is the long side of exactly one right-angled triangle whose other two sides
lie along the grid, so each sloped side becomes one triangle piece.
Neighbouring sides share a corner by construction, so slopes always meet
end to end and there is no place for a stray step. The fitter's work is
therefore to choose which lattice points are the corners.

```mermaid
flowchart LR
    S[One-cell fit:<br/>a fine staircase] --> T[Its corners are<br/>the candidates]
    T --> U[Shortest path through<br/>the candidates]
    U --> V[Polygon of level,<br/>upright and sloped sides]
    V --> W[Each sloped side:<br/>one triangle]
    V --> X[What is left:<br/>rectangles]
```

#### Finding candidate corners

The form is first fitted with one-cell pieces, as in 7.1, but in two
dimensions and with a finer $`8 \times 8`$ grid of samples per cell. Each
cell gets an empty square, a full square or one of four half-square
triangles, whichever disagrees least with the form. A cell exactly half
full, where empty and full are equally wrong, is settled by which way the
form's surface bends there. One cell either way along the surface from the
cell's middle, the form is just outside on both sides on the top of a crown,
where the surface bends away; there the cell is filled, or the outline would
have a notch in it. Under a crown, as on the underside of an arch, the form
is just inside on both sides; there the cell is left empty, or a square
would hang below the soffit, which the corner search then turns into a
point hanging down. Where the two sides disagree, as on a straight slope,
the cell is filled if at least two of the cells beside it hold something. The
boundary of this one-cell fit is a fine staircase with 45° corners that hugs
the true outline, and the lattice points along it are the candidates.

#### Cutting the outline into stretches

The staircase is then cut where it truly turns back, at its highest,
lowest, leftmost and rightmost places (`turning_points`). A turn counts
only if the outline comes back by two cells or more, because a wobble of
one cell is just the one-cell fit rounding. Between two cuts, the outline
runs one way in $`x`$ and one way in $`y`$, like one quarter of a circle.
The cuts matter because a triangle's long side can only stand in for a
stretch that runs one way, so every stretch can be solved separately.

#### Choosing corners by a shortest-path search

Along each stretch, the corners are chosen by a **shortest-path search**
(`Search::cheapest`). Think of planning a journey along a road with many
possible overnight stops. Each day's travel has a cost, and you want the
cheapest whole journey. You do not need to try every combination of stops.
For each stop in turn, the cheapest way to arrive there is the cheapest way
to reach some earlier stop plus the cost of the last day, and the earlier
stops have already been worked out. This method, which builds the best
answer from the best answers to smaller problems, is called dynamic
programming. It finds the exact best journey in a fraction of the time it
would take to try them all.

Here the stops are the candidate corners, and a "day" is one side of the
polygon. Going from candidate $`i`$ to a later candidate $`j`$ in one side
costs

```math
\text{cost}(i \to j) = \underbrace{e(i, j)}_{\text{area between the side and the true outline}} + \underbrace{\lambda}_{\text{cost of a corner}}
```

The first term, $`e(i, j)`$, is the disagreement the side brings. In the
program it is how much the side's triangle gets wrong, less what the
one-cell pieces it replaces got wrong. The second term, $`\lambda`$, is a
fixed cost for each corner of the polygon. The search finds the chain of sides with the
least total cost. $`\lambda`$ is 0.1 of a cell (`CORNER`). It favours
slopes, because a step is two corners where a slope is one, so a slope
wins whenever it fits as well as the step. It is kept small because a
tenth of a cell is about the least disagreement that can be seen at all,
and it is the only cost besides disagreement: there is no price on a
brick (section 9).

For example, take a stretch where the true outline climbs 1 cell over 3
cells across, and suppose the one-cell fit there is a level tread 2 cells
long followed by a 45° chamfer. That is two sides, and pays the corner
cost twice. One side from start to end is a single triangle 3 by 1, and
pays it once. If the triangle gets the area about as right as the two
sides did, it costs $`\lambda`$ less, so it is chosen.

#### Turning one way

Chosen on area alone, a slope that the lattice has no single side for is
made by alternating the two nearest slopes: 1 in 1, 1 in 2, 1 in 1, 1 in 2.
This is fractionally closer by area, but it turns left, right, left, right.
Seen from above, the result is a curve with a ripple in it. So the search
also charges three quarters of a cell every time the outline changes the
direction it is turning in. A curve really bending one way pays nothing, and
an S-bend pays once. Because of this charge, the state of the search is a
corner together with the way the outline last turned, and the sides come out
in order of slope. These lines of `Search::cheapest` add the charge:

```rust
                        let now = match turn {
                            0 => was,
                            1 => 1,
                            _ => 2,
                        };
                        let wiggle = if was != 0 && now != was { WIGGLE } else { 0 };
                        let total = earlier.cost[was] + cost + wiggle;
```

`turn` is 0 for straight on, 1 for one way and anything else for the other.
`was` is the way the outline last turned (0 if it has not turned yet), and
`WIGGLE` is the three quarters of a cell, counted in samples.

#### Thin walls, rings and filling

Where the two faces of a thin wall want the same cell, the larger triangle
has it, and the stretch on the other face is solved again around what was
taken. This is repeated up to four rounds. The longer stretches, which are
the outer faces of curves, are solved first.

A ring is moved half a cell where needed so that its edge runs along
lattice lines where it crosses an axis (`off_lattice` in `spec.rs`). Left
half a cell off, that straight part of its edge fits best by area as a row
of small triangles, each half a cell, which looks like the teeth of a saw.
An open band, such as an arch, is run on half a cell past its end points
where those sit at cell centres. Cut off exactly at the end points, the band
would cover half of each end cell, and half a cell is the one amount no
brick can build.

An arch is the exception to moving a band aside. Its feet sit at cell
centres, so an arch two cells thick has the edges of each foot half way
across a cell, and the band has to move half a cell to put them on lattice
lines. Moved half a cell to one side, an arch whose feet were an odd number
of cells apart lost its symmetry: its middle had been on a lattice line and
now ran down the middle of a column of cells. Ramps rising from the two
sides cannot meet inside one cell, so that column was built as one tall
cube, which left a hole at the crown and a brick hanging below the arch.
So an arch is moved apart instead (`lay_band` in `spec.rs`): each foot goes
half a cell outward, which still puts its edges on lattice lines, and the
curve between is stretched to match, which leaves the arch's middle where
it was. For an arch 41 cells across and 8 thick, the change took the
discrepancy from 2.9% to 1.8% and removed the hole, the hanging brick and a
pair of ramps that overhung each other near the feet.

The finished polygon is filled with the triangles of its sloped sides and,
for everything else inside it, rectangles found by a sweep across the rows
(`scan_fill`). The discrepancy is then measured from the finished pieces
sample by sample.

An earlier version chose each triangle separately on its own merit. It
measured slightly closer and left a step wherever two triangles' ends did
not happen to meet, and patching those afterwards never fully worked. That
is why continuity is now built into the structure, as one outline, instead
of repaired afterwards.

#### A cube is an outline with square corners

A cube has no fitter of its own
([core/src/spec/cube.rs](../core/src/spec/cube.rs)). It is a rectangle
pushed through the box's shortest length, fitted by the outline fitter
like a band or a filled curve. An outline that runs along lattice lines
is all whole cells to that fitter, which joins them into the largest
boxes it can. A solid cube no longer than the longest brick is therefore
one brick, and a cube is built with no discrepancy. Laying the boxes out
directly would have been a few lines of code. The outline was used so
that stepping stones and tile patterns, which are laid on a flat outline,
work on a cube with nothing further written.

Each pair of sides is put on lattice lines a whole number of cells apart.
With $`r`$ for the cube's half side, $`s_k`$ for its stretch along axis
$`k`$ and $`c_k`$ for its middle, the length and the two sides are

```math
\ell_k = \max\big(1,\ \text{round}(2\,r\,s_k)\big), \qquad a_k = \big\lceil c_k - \tfrac{\ell_k}{2} - \tfrac{1}{2} \big\rceil, \qquad b_k = a_k + \ell_k
```

For example, a cube with $`r = 8.5`$ and its middle at 0.5 has
$`\ell = 17`$, $`a = \lceil -8.5 \rceil = -8`$ and $`b = 9`$, which is
centred on 0.5. A length that cannot be centred on the middle, an even
one about the middle of a cell or an odd one about a
lattice line, lies half a cell to the low side.

The axis the rectangle is pushed through is the one the cube is shortest
along, and of two as short as each other the later one, so that a cube
with all sides equal is built through its height (`through`). A pattern
is pushed through the same axis, so it shows on the largest face.

The outline is the rectangle itself, from its four corners. A curve's
band is everything within half its thickness of a path, which rounds the
outside of every corner, and a frame drawn that way came out with its
corners cut off.

A hollow cube is one of two things, by its size:

| The hollow cube | What is built |
|---|---|
| its walls would meet in the middle | a solid cube |
| too short for a hollow between a floor and a lid | a frame: the rectangle less a smaller one inside it, open through its shortest length |
| anything larger | closed on all six sides, as three outlines stacked: a slab, a frame and a slab |

Walls on four sides only, as a hollow pyramid is open underneath, would
have left a room without a floor or a tower without a shaft, depending on
which length happened to be shortest.

A cube one cell each way is laid directly as one brick, because the
outline fitter loses a square cell that stands alone. A cube with points
added to it is no longer a box and is handed on as a closed curve. A
cube is never a round tube.

### 7.3 Spheres, ellipsoids and domes

A sphere is laid out whole, by one rule, with no cell-by-cell choosing
([core/src/fit_round.rs](../core/src/fit_round.rs), `fit_round`). The rule
works because the equation of a sphere is a sum of one term for each axis.

<img src="images/sphere.png" width="700" alt="A solid sphere of radius 16: rings of flat facets, with no steps">

#### Turning the sphere's equation into a count

The sphere of radius $`r`$ is

```math
\frac{x^2}{r^2} + \frac{y^2}{r^2} + \frac{z^2}{r^2} \le 1
```

In words, a point is inside when the squares of its three distances from
the centre, each measured in units of the radius, add up to at most 1. This
is a sum of three separate terms, one per axis. Now cut each axis at chosen
distances $`t_0 < t_1 < \dots < t_K`$ from the centre, numbered 0 to $`K`$,
and choose them so that

```math
\left(\frac{t_i}{r}\right)^2 = \frac{i}{K} \quad\text{that is}\quad t_i = r\sqrt{i/K}
```

Each cut $`i`$ is placed so that its term in the sphere's sum is exactly
$`i/K`$. So a lattice point at cut numbers $`(i, j, k)`$ along the three
axes has $`x^2/r^2 + y^2/r^2 + z^2/r^2 = (i + j + k)/K`$. It is inside the
sphere exactly when

```math
i + j + k \le K
```

The curved test has become a sum of three whole numbers compared with
$`K`$. In `fit_round`, the corners of each box are tested this way:

```rust
                let within = |limit: usize| {
                    (0..8u8).fold(0u8, |m, corner| {
                        let sum: usize = (0..3)
                            .map(|k| lines[k][at[k] + (corner >> k & 1) as usize].1)
                            .sum();
                        m | ((sum <= limit) as u8) << corner
                    })
                };
```

For each of the eight corners of a box, it adds the three cut numbers and
switches that corner on if the sum is at most the limit. The result is a
corner mask, which is the brick for that box.

#### Why every box holds exactly one brick

The cuts divide space into boxes. Moving from a box's inner corner (the one
nearest the centre) to any neighbouring corner raises one cut number by one.
So a box's eight corners have index sums $`s, s+1, s+1, s+1, s+2, s+2, s+2, s+3`$,
where $`s`$ is the sum at its inner corner. Which of them are inside depends
only on how $`s`$ compares with $`K`$:

| $`s`$ compared with $`K`$ | Corners inside | Brick |
|---|---|---|
| $`s + 3 \le K`$ | all 8 | cube |
| $`s + 2 = K`$ | 7 | cut cube |
| $`s + 1 = K`$ | 4 | tetrahedron |
| $`s = K`$ | 1 | none (a point) |

Every row is one of the shapes, so every box is nothing, a whole box, or
one stretched brick. Where the centre is in the middle of a cell, the two
cuts either side of the middle are both numbered 0, and a box between them
has corners whose sums do not rise along that axis. The same count then
gives a ramp. Neighbouring boxes share their corners, so every brick meets
its neighbours face to face. The surface has no steps and no gaps by
construction, and with the ideal cuts every corner on the surface lies on
the sphere.

#### A worked example

Take a sphere of radius $`r = 4`$ centred on a lattice point, and
$`K = 2`$. The ideal cuts are $`t_0 = 0`$, $`t_1 = 4\sqrt{1/2} \approx 2.83`$
and $`t_2 = 4`$. The cuts must be whole numbers of cells, so they become 0,
3 and 4. Here is the quarter of the slice $`z = 0`$, with each lattice point
marked with its index sum $`i + j`$ (the $`z`$ number is 0) and whether
that sum is at most $`K = 2`$:

```
             x = 0     x = 3     x = 4
  y = 4      2 in      3 out     4 out
  y = 3      1 in      2 in      3 out
  y = 0      0 in      1 in      2 in
```

Now take the boxes of the bottom layer, from $`z = 0`$ to $`z = 3`$:

| Box, in cells | Sum at inner corner $`s`$ | Rule | Brick |
|---|---|---|---|
| $`x`$ 0 to 3, $`y`$ 0 to 3 | 0 | $`s + 2 = K`$ | cut cube, 3 by 3 by 3 |
| $`x`$ 3 to 4, $`y`$ 0 to 3 | 1 | $`s + 1 = K`$ | tetrahedron, 1 by 3 by 3 |
| $`x`$ 0 to 3, $`y`$ 3 to 4 | 1 | $`s + 1 = K`$ | tetrahedron, 3 by 1 by 3 |
| $`x`$ 3 to 4, $`y`$ 3 to 4 | 2 | $`s = K`$ | nothing |

In the layer above, from $`z = 3`$ to $`z = 4`$, only the box over the
centre has $`s = 1`$ and holds a tetrahedron. So one eighth of this sphere
is four bricks: one cut cube and three tetrahedra. The corner at
$`(4, 0, 0)`$ lies exactly on the sphere. The corner at $`(3, 3, 0)`$ is
$`\sqrt{18} \approx 4.24`$ from the centre instead of 4, because the cut
2.83 had to be rounded to 3. That rounding is the only error left, so the
cuts are placed to keep it small.

#### Putting the cuts on the lattice

The ideal cuts $`r\sqrt{i/K}`$ are not whole numbers, and rounding each one
on its own gives uneven gaps such as 2, 1, 2, 1, which make a surface that
folds in and out along every ring. So the cuts are chosen together by
dynamic programming (`cuts` in `fit_round.rs`), the same kind of search as
in 7.2, under two rules. Every gap must be at least one cell, and gaps must
never grow going outwards. The second rule keeps the solid convex, without
dents. The search works from the outside in, because the outer gaps are the
narrow ones and those are the ones the lattice constrains.

#### Choosing K

$`K`$ is the number of rings of facets. More rings means finer facets, but
each cut is then nearer its neighbours than rounding can place it. The
program tries every $`K`$ the lattice has room for, each with the corners
aimed at the true surface and also slightly outside it (0.15 and 0.3 of a
cell). It scores each against the true solid without building anything,
from the cut positions alone. The best four are then improved by moving one
cut a cell at a time while the score improves, and the best result is kept.
About one ring per two to three cells of radius is typical.

#### Ellipsoids, domes and shells

An ellipsoid uses the same method with a different radius on each axis. A
dome or a segment is cut off flat at one of the cuts along $`z`$, so its
flat face is a layer of whole boxes. A hollow shell is the same solid with
a smaller one taken out, so the corners with $`i + j + k \le K - m`$ are
hollow. The wall is then $`m`$ numbered layers thick, and $`m`$ is at
least 2. With $`m = 1`$, a box could have both the outer and the inner surface
passing through it, and one box can hold only one brick. A shell needs a
wall of about 2.5 cells or more for the lattice to have room. Thinner walls
fall back to the cell-by-cell fitter of 7.1.

#### A vault: the halves pulled apart

A sphere whose **Elongate** is Vault, stretched longer than round, keeps
a round part as wide as it is across its narrower way (x or y), no taller
than that, and is straight for the rest (`rotunda::Plan`; the user,
2026-11-21): a dome raised taller than it is wide stands on upright walls,
and one stretched longer one way is a barrel vault with domed ends. Its
solid is the round part swept along a box of half-lengths $`h`$, the
straight lengths, about its middle: a place $`q`$ from the middle is
asked of the ellipsoid as $`q - \mathrm{clamp}(q, -h, h)`$
(`sdf::Field::Ellipsoid`'s `straight`).

The lengths are whole cells, and that is all the lattice needs: along each
axis with a length, the cuts below the middle are moved down by it and
those above up (`fit_round::vaulted`), a cut on the middle is made two, and
the gap between is laid with cuts numbered 0, as the middle's are. Every
box across the gap has both ends numbered alike, which is the flat-middle
case of the method: its brick is the shape the middle box holds, pushed
straight across. So the walls and the barrel are the round part's own
middle section pushed along, piece for piece, and the round part is the
ellipsoid's halves, unchanged, at either end; the faceting is as smooth as
the dome's, with no seam. Cuts are laid in the gap at most a longest brick
apart, and where a dome's flat cut falls within the walls a cut is laid
there too. A length that rounds to nothing leaves the axis as Stretch has
it, so a vault no longer than round is the stretched sphere's bricks.

### 7.4 Pyramids

A pyramid uses the same box layout with a different rule
([core/src/fit_pyramid.rs](../core/src/fit_pyramid.rs), `fit_pyramid`).
Number the cuts across the base from the middle outwards, and the levels
from the base upwards, with $`L`$ levels in all. A corner is inside the
pyramid when

```math
\max(i_x, i_y) + i_z \le L
```

Here $`i_x`$ and $`i_y`$ are the corner's cut numbers across, and $`i_z`$ its
level. The larger of the two numbers across says how far out the corner is,
measured in the square rings a pyramid's level is made of. Adding the level
says that each step up shrinks the allowed ring by one. In code:

```rust
                let under = |lower: usize| {
                    (0..8u8).fold(0u8, |m, corner| {
                        let number = |k: usize| lines[k][[x, y, z][k] + (corner >> k & 1) as usize].1;
                        m | ((number(0).max(number(1)) + number(2) + lower <= levels as usize) as u8) << corner
                    })
                };
```

With this rule the boxes hold ramps on the four slopes and hips on the four
ridges. The bricks are exactly the pyramid's four slopes. For example, centre a pyramid on a lattice
point with $`L = 1`$. Each quarter is one box from the middle to the edge
and from the base to the apex. Its corners at the base have
$`\max(i_x, i_y) + 0 \le 1`$, so all four are inside; at the top, only the
corner over the middle has $`0 + 1 \le 1`$. Four base corners and one apex
corner are a hip. So that pyramid is four hips and nothing else. The number
of levels $`L`$ is as small as keeps every brick within the longest
allowed.

<img src="images/hollow-pyramid.png" width="700" alt="A hollow pyramid seen from underneath: sloped bricks line the inside, with an inner corner brick running up each ridge">

A hollow pyramid seen from underneath.

A pyramid that is not filled is hollow, a tent open underneath. It has a
smaller pyramid, $`\max(i_x, i_y) + i_z \le L - 2`$, taken out of it. The
inner one is two levels lower for the same reason a shell's wall is two
layers thick, which is that no box then has both the outer and the inner
slope passing through it. The bricks on the inside are what the smaller pyramid's bricks
would leave of their boxes. A ramp leaves a ramp, and a hip leaves an inner
corner, which runs up each inside ridge. $`L`$ is chosen to divide the
height and both half-widths evenly, so that the slopes stay flat. The wall
then comes out near the thickness asked for, but not exactly.

### 7.5 Round tubes and tori

A round tube along a curve lying flat, and a torus, are built as a pipe
whose cross-section is an octagon ([core/src/fit_stack.rs](../core/src/fit_stack.rs),
`pipe`). An octagon is the roundest section bricks allow, because ramps
make 45° faces. It has a flat top, a wall each side, and a sloped chamfer
between them, all running along the curve.

```
       ______
      /      \      the chamfer: c cells in, c cells up
     |        |     the wall
     |        |
      \______/
     <---w---->
```

<img src="images/torus-section.png" width="700" alt="Close view of a torus from low down: a level top, a sloped chamfer, an upright wall and a chamfer underneath, all running along the tube">

For a section $`w`$ cells across, the sloping sides are as long as the flat
ones when each chamfer is

```math
c = w\left(1 - \tfrac{1}{\sqrt{2}}\right)
```

rounded to whole cells. This comes from the regular octagon: its slanted
side, $`c\sqrt{2}`$ long, equals its flat side, $`w - 2c`$. For a tube 8
across, $`c = 8 \times 0.293 \approx 2.3`$, so the chamfer is 2 cells. In
`spec.rs` it is one line, which also stops the chamfer short of the middle:

```rust
    let chamfer_of = |count: i32| ((count as f64 * (1.0 - std::f64::consts::FRAC_1_SQRT_2)).round() as i32).min((count - 1) / 2);
```

The program also chooses between the whole number of cells just below and
just above the asked thickness, whichever makes an octagon nearer the
circle in area. A tube 6.5 across is far closer to an octagon 6 across (28
cells in section, against the circle's 33) than to one 7 across (41).

The pipe is built wall first, then the chamfers.

1. The band of the tube's full width is fitted as an outline, as in 7.2.
2. The chamfer is cut back from that outline towards the narrower top. Each
   level or upright side of the outline gets a ramp; the triangle of each
   sloped side becomes a tetrahedron; and where two sides meet there is a
   corner brick. An inside corner between two ramps is an inner corner.
   Each of these bricks spans all the chamfer's layers at once.
3. The same is done at the underside.

These bricks share whole faces and start exactly on the wall, so the
chamfer is one continuous surface. Internally the chamfer is worked out as
the air above it growing inwards from the air around the wall (`grow`), and
each block of air becomes the brick that fills the rest of its box. Because
it is the air that grows, where bricks from two sides of a tight curve
would cross and one must be left out, what remains is solid standing a
little proud, not a hole.

The wall's outline is fitted knowing that the top will be cut back from it
(`fit_planar_towards` in `fit_planar.rs`). A sloped side is charged for
landing the top's outline off the true surface. A level or upright side
shorter than the chamfer is charged for the corner bricks it has no room
for. And no sloped side may be deeper than the chamfer.

The chamfer was first built the other way, outwards from the narrow top
band. Where that band ran diagonally it could only be fitted as a staircase,
its chamfer bricks collided and were dropped, and the wall was left with
holes. A ring of radius 19 had 29% of its faces stepped that way and has 1%
now.

A torus is a circle built as a round tube, and needs nothing of its own.
Stretched within its plane, the circle becomes an ellipse; stretched across
its plane, the tube becomes that many times as deep as it is wide, an oval
in section. Filled, every layer takes in everything the circle encloses,
which makes a disc with a rounded rim. The **Protruded** option builds the
tube differently, as flat bands of different widths stacked side by side.
That is smooth along the curve and stepped across it.

### 7.6 Profiles spun about an axis

A vase, a bell or a bowl is a profile spun about an upright axis, like a
pot on a potter's wheel ([core/src/fit_lathe.rs](../core/src/fit_lathe.rs),
`fit_lathe`). Its section, the outline in the half-plane of (distance from
the axis, height), is fitted as an outline, as in 7.2. Each side of that
outline becomes a ring when spun:

<img src="images/revolve.png" width="700" alt="A vase made by spinning a profile about an upright axis, in a green blend">

| A side of the section | becomes |
|---|---|
| upright | a wall standing on a circle |
| level | a flat face |
| sloped | a ring whose circle shrinks as it rises |

Each circle is itself fitted as an outline. A sloped ring is then exactly
the chamfer of a pipe from 7.5: the outline of its wide end is cut back to
its narrow end. Each ring's wide outline is fitted for that ring, knowing
how far in its narrow end is, because the depth of the chamfer's bricks is
set by the outline's own triangles. Reusing one outline for the next ring
was tried first, and made a cone bulge between its four axes.

Sloped sides of the section are kept to one cell across or one cell up, so
that the bricks of a wall's two faces keep to their own cells. That can be
done two ways, during the fitting or after it. Neither is better for every
form, since a straight cone suits one and a thin curved wall the other. So both
are built, both are measured, and the one with the lower discrepancy is
kept. While a form is being dragged, only the first is built, for speed.

#### Creases

A hollow form has two faces, the outer face and the wall of its hollow, and
in two kinds of place they end on the same circle. One is the crest of a
lip, where the solid between the faces comes to an edge. The other is the
bottom of a groove, where the air between them does. Both are called a
crease here.

Since each ring's outline is fitted for that ring, the two rings that end on
a crease's circle had two outlines of it, which differ by slivers. Along one
face that is only a ledge a fraction of a cell wide. At a crease the bricks
of the two rings lie against each other all the way round, and a sliver puts
the boxes of one ring in the cells of the other, so none of them fit. They
were built as whole cells, a ring of steps round every crease.

The two rings of a crease are now built on one outline of its circle
(`Crease` in `fit_lathe.rs`).

1. The ring that narrows away from the crease is cut back from that outline,
   as any ring is. The ring that widens away from it is grown outwards from
   the same outline, which the chamfer's code (`grow`) does equally well. A
   wall that ends in a crease stands on the outline.
2. Under a level or upright side of the outline, the two rings' ramps lie
   back to back in separate boxes. Under a sloped side they need the same
   box, because that side crosses its box on the diagonal and each ring's
   face comes to the diagonal from its own side. The two bricks share the
   box, one on each side of the diagonal, as the two halves of a cell
   folded along it. In a groove they are two tetrahedra. On a
   ridge they are two half outer corners, which together make a roof with
   its ridge along the diagonal.
3. Two bricks share a box only if they go through the same layers. Where
   the two sides of the section that meet in a crease differ in height, the
   taller is cut at the height of the shorter (`level_creases`). Part of it
   becomes a wall, since a sloped side taller than its neighbour is only
   one cell across.

The shared outline is fitted for the shallower of the two rings, so that
both can use every sloped side of it. The deeper ring then stands up to a
cell proud just inside the crease, as a reused outline always does.

On a bell with an upturned lip, built as a shell 3.5 cells thick, the
stepped share of the surface fell from 11.8% to 5.6%, and the ring of whole
cubes round the lip's crest is gone.

A wall whose bricks will not fit, because the wall is so thin that the
boxes of its two faces cross, is built cell by cell along that face: a
staircase within half a cell of it. Its bricks' whole boxes were built solid
before, and stood as far out as a box is deep.

### 7.7 Curves that do not lie in one plane

A spline or Bézier curve whose points do not all lie in one plane of the
grid has no outline to lay out. A spline through points at different
heights that also wander from side to side is one. Such a curve is fitted
cell by cell (7.1). Its band is built as a round tube as thick as the band,
because a band needs a plane to be wide in, and this curve has none. An
arc or an arch tilted against the grid does have a plane of its own, and
keeps its band of rectangular section in that plane (`curve` in
[core/src/spec.rs](../core/src/spec.rs)).

A flat curve pulled out of its plane by an added point was once built
another way: as columns standing between a sloped top and a sloped
underside, with the part still in the plane keeping its flat bricks.
Added points were removed from every form but a patch of grass, because
they gave bad results on the sphere and on every other form, and that
builder went with them. No curve without an added point ever reached it.
A curve that lies flat cannot leave its plane by being mirrored either:
the mirror moves points only along its own axis, and a curve lying flat
across that axis never crosses the mirror, so it is kept whole.

### 7.8 Stepping stones

A flat band or a filled outline can be laid as separate stones in place of
solid brick ([core/src/pattern.rs](../core/src/pattern.rs)). The stones
follow whatever region the form gives: the band along a curved path, a
ring, a disc. With a gap between them they are a path of stepping stones.
With the gap at 0 they are fitted together, as in a stone wall or a paved
floor.

<img src="images/stepping-stones.png" width="640" alt="A curved path laid as stepping stones">

<img src="images/pattern-stones-fitted.png" width="420" alt="A square floor of stones of many shapes fitted together with the gap at 0, each stone one colour, meeting its neighbours along straight shared edges with sharp corners, and a few slivers left bare along the floor's rim">

#### Scattering the stones

Points are scattered over the region, one for each stone, by throwing
darts. A dart is a random place in the region, and it is kept only if it is
no nearer than a least distance to every point already kept. This is
called Poisson disc sampling. It spreads the points evenly, the way stones
are, without the rows and columns a grid would show. The least distance is
the **Stone size** made smaller by the **Uneven** setting, so uneven stones
are allowed to crowd.

The random places come from a small number generator started from the
form's **Seed**. One seed therefore always gives the same path of stones,
and the next seed a different one.

#### The shape of a stone

A stone is the ground nearer its own point than any other point. This
division of ground among points is a Voronoi diagram. The edge between two
stones is the line half way between their points, so a stone is a polygon.

Take a stone grown from the point $`s`$ and a neighbour grown from $`t`$.
How far a place $`p`$ is on the stone's own side of the line half way
between them is

```math
e_t(p) = \frac{\lvert p - t\rvert^2 - \lvert p - s\rvert^2}{2\,\lvert t - s\rvert}
```

This is positive on the stone's side, zero on the line and negative past
it. For example, with $`s`$ at the origin and $`t`$ 8 cells away along x,
the place 1 cell along x gives $`(49 - 1)/16 = 3`$, which is its distance
from the line at $`x = 4`$.

A place is inside the stone when it is on the stone's side of every such
line by at least half the gap $`g`$, and that far inside the region's edge
too. Writing $`e_0(p)`$ for the distance inside the region's edge, the test
is

```math
\min_t\, e_t(p) \ge \tfrac{g}{2}
```

With the gap at 0 the test is $`\min_t e_t(p) \ge 0`$, and two neighbouring
stones meet along the line between them.

That gives a polygon with sharp corners. A stone's corners are rounded, so
the smallest of the distances is replaced by a smooth version of the
smallest,

```math
m(p) = -\frac{1}{k}\,\ln \sum_t e^{-k\,e_t(p)}
```

Where one distance is much smaller than the others, the sum is almost its
one largest term and $`m`$ equals that distance, so the edges stay where
they were. Where two distances are nearly equal, at a corner, $`m`$ falls a
little below both, which draws the corner in and rounds it. The number
$`k`$ sets how tight the rounding is, and is 2.5 per cell, which rounds a
corner over about half a cell. A rounder setting was tried first. It fell
short of the true smallest along the whole of every edge, since a small
stone has several lines within a cell or two of any place on its edge, and
the stones came out a cell and a half short all round.

The smooth smallest differs from the plain smallest only near a corner,
where two distances are within a cell or so of each other. `Stone::eval`
therefore finds the plain smallest first. Where that puts a place well
inside the stone or well outside, the answer is taken from it, and the
exponentials are worked out only for the places that are left. Taking the
exponential of every distance at every place was most of the time a path of
stones took: 170 ms for a path that takes 20 ms as solid brick.

```rust
        // how far the smooth least can fall below the plain least, with room to spare
        let near = 2.0 / self.sharp;
        let mut least = f64::INFINITY;
        for (towards, far) in &self.lines {
            least = least.min(far - towards.dot(p));
        }
        if least < self.half_gap - near {
            return self.half_gap - least; // well past a neighbour's line: outside
        }
        let edge = -region(p);
        let least = least.min(edge);
        if least < self.half_gap - near || least > self.half_gap + near {
            return self.half_gap - least;
        }
        let mut sum = (-self.sharp * edge).exp();
        for (towards, far) in &self.lines {
            sum += (-self.sharp * (far - towards.dot(p))).exp();
        }
        self.half_gap + sum.ln() / self.sharp
```

Each line is kept as a direction towards the neighbour and the line's
distance along it, so `far - towards.dot(p)` is $`e_t(p)`$.

#### Fitting the stones

Each stone is fitted by itself with the outline fitter of 7.2, so every
edge of every stone gets the sloped bricks an outline of its own gets. The
stones were first fitted all at once, as one solid of many parts. Two
stones either side of a narrow gap then wanted cells of the same box for
the triangles of their facing edges. The fitter gave the box to one stone,
and the other's edge was finished in steps, which left it with a corner
missing its wedge.

Fitted apart, the sloped bricks of two facing edges may lie in boxes that
share cells. Both bricks are kept when their solid halves do not meet,
because the gap then runs between them. Whether they meet is tested at nine
places in every cell the two boxes share.

A fit may stray half a cell from its stone, so two fits can meet where the
stones themselves do not. A stone whose bricks would meet a stone already
laid is fitted again drawn in by half a cell, and then by a whole cell if
they still meet. A brick that meets one even then is left out.

#### Stones with no gap

With the gap at 0 every stone meets its neighbours, and stones fitted to
the lines between them do not meet exactly. Each fit strays up to half a
cell from its line, one stone's to this side and its neighbour's to that.
They overlapped in places, the later stone was drawn in, and seams up to a
cell wide were left round every stone: 5% to 38% of a floor was bare,
most where the stones were small.

Two stones meet exactly only if they are given the same edge, and an edge
that bricks can lay exactly from both sides. A straight line from one
corner of the grid to another is such an edge. It is the sloped side of a
right triangle, or of a few alike end to end, and the triangle on its other
side fills the rest of the same box, as the two halves of a cut tile do.

So with no gap each stone's outline is drawn with its corners moved to the
nearest corners of the grid (`Stone::outline` in `pattern.rs`). The
outline is the stone's ground cut out of a box by the line half way to
each neighbour in turn
([Sutherland and Hodgman's clipping](https://en.wikipedia.org/wiki/Sutherland%E2%80%93Hodgman_algorithm)).
A corner is where three stones meet. Each of the three works it out from
the same three points and moves it to the same corner of the grid, so the
two stones either side of an edge have the same two ends for it. Each
stone is then fitted to its outline by itself, on its own thread as
before, and the outline fitter lays an outline of grid corners exactly.

<img src="images/pattern-stones-fitted-close.png" width="420" alt="A close view of stones fitted with no gap: each edge between two stones is one straight line of sloped bricks, shared by both">

A stone's corners are sharp this way, where with a gap they are rounded,
because a rounded corner would be a hole where three stones meet. A corner
moves by up to seven tenths of a cell, which changes a stone's shape a
little and not its size.

What is left is slivers, of two kinds.

- At the rim of the region an edge ends on the rim and not on a corner of
  the grid, and the two stones may be fitted differently there. A piece
  that would overlap a stone already laid is cut down to the whole cells
  of it that are free, so the hole is the sliver that was amiss and not a
  whole brick.
- An edge that is nearly level (13 cells along for 1 across) is now and
  then fitted as a slope from one side and as a step from the other.

Measured over four floors, four places to a cell, 0.1% to 0.6% of the
ground more than a stone and a half in from the rim is bare, and 0.4% to
4% of the whole floor. Nothing is filled twice away from the rim.

Two other ways were tried. Fitting each stone to the bricks of those laid
before it asked the fitter to follow another fit's staircase. It smooths
across a staircase by design, since a corner costs it something, so its
pieces overlapped the laid bricks and whole pieces had to be left out,
which left a floor with holes in it. Filling the seams afterwards cannot
work, because a seam between two sloped edges that do not match is a
sliver no brick fills.

#### A number for each stone

Every stone has a number, counted from 0 in the order the stones are laid
and starting again after 7, and each brick of a stone carries its stone's
number. The colouring **As the pattern has it** turns the numbers into
colours by the rule in
[Colours by feature](#colours-by-feature), so the bricks of one stone are
always one colour and up to eight colours are shared among the stones.

The number is given when the stone is laid. An earlier colouring worked the
stones out afterwards from the finished bricks alone (`pieces` in
`pattern.rs`), by sampling each brick's solid part and joining samples that
lie side by side. That function remains, and the tests use it to check
that a path's bricks fall into separate stones.

#### Stones round a box

A region's stones are pushed through the form, so on a **Cube** they
showed on its top and bottom and, on its sides, as their ends from top to
bottom (the user, 2026-11-24). A box with room for it is laid instead as
a core in the ground colour and stones over all six faces, each face's
stones $`d`$ cells deep, where $`d`$ is a fifth of the **Stone size**
rounded, and 1 at the least (`stones_box` in
[core/src/spec/faces.rs](../core/src/spec/faces.rs) and `lay_box_stones`
in [core/src/pattern/stones.rs](../core/src/pattern/stones.rs)). The box
needs more than $`2d + 1`$ cells each way, and a hollow one walls thicker
than $`d`$; a thinner box is a floor, and keeps its stones pushed through.

The points are scattered over the box's surface by throwing darts, as
over a region, and kept apart by their distance through the air. A point
is not kept apart from the points of the face opposite its own, which a
thin box has a few cells away: those are apart already round the edge,
and kept apart through the box too they thinned out both faces.

Each place on the box belongs to the stone whose point is nearest it
through the air. On one face those are the stones of its own points and
of the points on the four faces round it. A point $`b`$ on a face next to
it stands a height $`h_b`$ off the face's plane, and seen on the plane it
is at $`b'`$. A place $`p`$ on the face is as far from $`a`$ as from $`b`$
where

```math
\lvert p - a' \rvert^2 + h_a^2 = \lvert p - b' \rvert^2 + h_b^2
```

which is a straight line across the face at right angles to $`a'b'`$,

```math
\text{far} = \frac{\lvert b' \rvert^2 - \lvert a' \rvert^2 + h_b^2 - h_a^2}{2\,\lvert b' - a' \rvert}
```

along the direction from $`a'`$ to $`b'`$. With both heights 0 this is the
line half way between two points of one face, as before. The division is
a [power diagram](https://en.wikipedia.org/wiki/Power_diagram), and each
line is kept as a stone's other lines are, so the stones of a face are
shaped and fitted by the machinery above. A place on an edge is on both
faces, and as far from each point whichever face it is seen from, so the
line between two stones crosses the edge at the same place on both: a
stone that reaches an edge goes on round it as the same stone, with the
same number.

The faces are laid in the order of a patterned box (top and bottom, then
the two across x, then the two across y). Each takes its own cells less
the strips $`d`$ wide along its edges that the faces before it took, and
its region runs a stone past those cells, so that a stone is not drawn
in where it runs on over an edge: the cells cut it square there. The
stones are numbered 1 to 7, and the core, 0, shows in the gaps.

#### Why not wave function collapse

The patterns were asked for under the name of
[wave function collapse](https://github.com/mxgmn/WaveFunctionCollapse),
which fills a grid with tiles that agree with their neighbours. It does not
suit stones, for two reasons. Its rules reach only a few cells, and nothing
that local says how large a stone has grown, since the tiles that make a
stone's inside can be laid without end. Its output is also the grid's own
squares, where a stone wants an outline at any angle. Scattered points give
stones of a chosen size by construction and outlines the fitter can follow.
The tile patterns of 7.9 do not use it either, for the reasons given
[there](#why-not-wave-function-collapse-for-the-tile-patterns).

### 7.9 Tile patterns

A form can also be laid as a pattern of coloured tiles: medallions, a
rug, planks, bricks or cobblestone
(`lay_mosaic` in [core/src/pattern.rs](../core/src/pattern.rs)). A tile is
one cell. It is one colour, or it is cut along a diagonal into two
triangles of two colours. This section describes the pattern on a flat
band, a filled outline or a cube, where the tiles run through the form.
[Further on](#forms-that-are-not-flat-all-over-and-the-sides-of-a-box) it
is laid on the flat part of other forms and on the sides of a box.

Every style is drawn by a rule. The rule is a function that gives a number
for any place on the floor: 0 for the ground, and 1 to 7 for the parts of
the pattern. The tiles are decided from that function, and the numbers are
turned into colours afterwards (see
[Colours by feature](#colours-by-feature)). A rule can be asked about any
place at any size, so one rule draws a floor ten tiles across and a floor
two hundred across.

#### From a region to coloured bricks

The region is first fitted as the one solid it is, by the outline fitter of
7.2, so a patterned floor has the same smooth edge as a plain one. The
pattern then only colours the result, in four steps.

1. The region is cut into tiles of one cell. A tile is decided by the
   pattern only if the fit made its cell a whole cell. Where the edge cuts
   into a cell there is a sloped brick, which is one colour and is dealt
   with last (see [The edge](#the-edge-the-forms-own)). A
   tile within the **Border** setting of the edge is plain ground.
2. The style's rule decides every tile (see the next section).
3. A tile cut into two triangles becomes two sloped bricks of one cell
   each. The two fill one box between them, as the two halves of a sloped
   pair do anywhere else.
4. The remaining whole cells are sorted by colour and joined into bricks.
   Cells of one colour side by side in a row become one run, and a run is
   joined onto the brick above it when that brick is the same run in the
   same colour. Tiles of one colour side by side are therefore one brick
   and not a brick each.

Step 4 gives rectangles that are not always the largest possible. Finding
the largest would give fewer bricks still, and is a harder problem than a
floor's worth of bricks is worth.

The colours were first fitted one at a time, each colour's tiles as a
solid of its own. The outline fitter prefers a slope to a staircase, so it
turned the stepped edge between two colours of small tiles into a slope,
and it did so on both sides, which put bricks of two colours in one place.
Sorting whole cells cannot do that.

A tile could once be set larger than one cell, and wider than it was deep.
That drew the same pattern coarser or stretched and did nothing else a
player wanted, so a tile is now always one cell.

A pattern needs every one of its bricks: a rug 240 cells by 160 is some
twenty thousand bricks. When a brick budget still chose the brick size,
a pattern was exempt from it, because kept within a budget of 2,500 that
rug was built three times coarser. Every form is now built at the finest
size that fits (section 9), so a pattern needs no rule of its own.

The medallions and the rug are their own mirror images, and their tiles
are set out from the middle of the floor. Set out on the
grid's own lines, a floor that did not lie evenly on them had a part row of
tiles down one side and none down the other, and the pattern sat to one
side. The middle is placed on a corner of the grid and not in the middle of
a tile, because a figure about a corner is made of whole and half tiles. A
floor an odd number of tiles across therefore has one row left over, which
stays plain. Planks, bricks and cobblestone have no middle and are set
out on the grid's lines.

#### How a tile is decided from four samples

A tile's two diagonals cut it into four quarters, towards its top, right,
bottom and left sides. The rule is asked for the number at one place in
each quarter, and the four answers decide the tile (`tile_at`):

| The four samples | The tile |
|---|---|
| all four alike | one colour |
| top and left alike, bottom and right alike, the two pairs different | cut from bottom left to top right, one colour each side |
| top and right alike, bottom and left alike, the two pairs different | cut from top left to bottom right, one colour each side |
| anything else | one colour, the colour at the tile's middle |

```rust
    // the quarters towards the tile's top, right, bottom and left sides
    let [top, right, bottom, left] = [(0.5, 1.0 / 6.0), (5.0 / 6.0, 0.5), (0.5, 5.0 / 6.0), (1.0 / 6.0, 0.5)].map(|(dx, dy)| colour(x + dx, y + dy));
    if top == left && bottom == right && top != bottom {
        [top, ON_CUT, ON_CUT, bottom] // cut from bottom left to top right
    } else if top == right && bottom == left && top != bottom {
        [ON_CUT, top, bottom, ON_CUT] // cut from top left to bottom right
    } else if top == right && right == bottom && bottom == left {
        [top; 4]
    } else {
        [colour(x + 0.5, y + 0.5); 4]
    }
```

A tile is kept as the colour at each of its four corners. The two corners
a cut runs through belong to neither triangle and are marked `ON_CUT`.

An edge between two colours that runs along the grid or along its
diagonals is therefore drawn exactly, and an edge at any other angle is
drawn as the nearest run of whole and cut tiles. The diagonals are the only
slopes on offer because a tile is one cell, and one cell is cut in two only
corner to corner. This is why the rules below are built from lines along
the grid and at 45 degrees wherever they can be.

#### Medallions: bands of a distance measure

<img src="images/pattern-medallions.png" width="420" alt="A square floor of medallions: ringed squares, lozenges and octagons repeated in rows, their outlines joined where they meet, in cream, terracotta, blue and ochre">

Medallions repeats a few ringed figures over the whole floor. Each figure
is a lozenge, a square or an octagon, and each is described by a measure of
how far a place is from it. For a figure with its middle at
$`(c_x, c_y)`$, write $`a = \lvert u - c_x\rvert`$ and
$`b = \lvert v - c_y\rvert`$ for how far the place $`(u, v)`$ is from the
middle across and along. The measure is

```math
f(u, v) = \max\left(a - w,\ \ b - h,\ \ a + b - s\right)
```

The three limits are half the figure's width $`w`$, half its height $`h`$,
and the most that $`a + b`$ may be, $`s`$. A limit that is left out is no
limit. The third alone gives a lozenge, the first two a rectangle, and all
three an octagon. The measure is 0 on the figure's outline, negative
inside it, and grows steadily with distance outside it. For example, a
lozenge with $`s = 3`$ at the origin gives the place $`(4, 1)`$ the measure
$`4 + 1 - 3 = 2`$, two tiles outside it.

One number is worked out for every place, the least of all the figures'
measures there, and the floor is cut into bands one tile wide by its whole
part:

```math
d(p) = \min_i f_i(p), \qquad n(p) = \lfloor d(p) \rfloor
```

The seed draws a short run of bands that are on and off by turns: one to
three pairs of on and off, one or two bands wide each, starting with a band
that is on. Band $`n`$ is on when entry $`n \bmod m`$ of the run is on, where $`m`$
is the run's length, and the run repeats inwards as well as outwards. A
place in a band that is on takes the number of the figure nearest it. A
place in a band that is off is ground.

Because the first band is on, every figure has its outline. Because the run
repeats, every figure is ringed inside and out by bands of its own shape.
Taking the least of the measures is how two distance functions are joined
into one solid in section 5, so where the bands of two figures meet they
join into one outline round both. That joining gives the pattern its
crowded, interlocked look without any rule about which figure may sit
beside which.

The measures are made of $`a`$, $`b`$ and $`a + b`$, which change by whole
tiles along the grid's lines and along its diagonals. A band's edge
therefore runs along the grid or at 45 degrees, the two directions a tile
shows exactly, and nearly every tile is a whole tile or a cut one. The few
tiles where several figures' bands meet take the colour at their middle.

The repeat is $`P`$ tiles each way, with $`P`$ an even number from 8 to 16
as the seed has it, or less on a floor too small for that. A place is folded onto one eighth of a repeat before it is
measured: each coordinate is taken as its distance from the nearest
multiple of $`P`$, and the larger of the two is put first. Four figures are
placed in that eighth, at the middle of the repeat, at its corner, at the
middle of its side and at one place between. Folding makes every repeat its
own mirror image eight ways from four figures.

#### The rug: a medallion carpet

<img src="images/pattern-rug.png" width="640" alt="A rug 240 tiles by 160 in dark red, dark blue, gold and ivory: a chain of lozenges and a border with a swinging stem and flowers round the edge, a lobed medallion of four layers at the middle with a pendant at each end, a quarter figure in each corner, and coiling stems with flowers over the field">

The rug is set out as a medallion carpet of Tabriz or Kashan is, with each
part on a ground of its own colour (`rug_garden`). One quarter of it is
drawn and the other three are its mirror images. From the edge inwards it
has these parts.

| Part | What it is |
|---|---|
| Guard | a line, a chain of small lozenges, a line. A lozenge is two tiles across and made of four tiles cut on the diagonal, so the chain is exact on the grid and meets itself at a corner. |
| Main border | on a dark ground, one stem swinging from side to side as a sine curve, a flower in every hollow of the stem on one side and the other by turns, and a small knot wherever the stem crosses the middle |
| Second guard | as the first, and then the field |
| Medallion | at the middle of the field, up to four layers one inside the next. Each layer has a ring of pointed lobes with round ones between them, an outline, a ground of its own and a bud in every pointed lobe. A flower is at the heart, and a pointed pendant and two lozenges hang from the medallion at each end of the rug's longer way. |
| Corner pieces | a quarter of such a figure in each corner of the field |
| Field | scrolls: a stem coiling in to a flower, with leaves along it. Small flowers fill what is left. |

##### A layered figure

A layer of the medallion is the places within a round body or within one
of the lobes that stand out from it. A round lobe is a disc. A pointed
lobe is what two equal discs have in common, set a little to each side of
the lobe's axis: two bows meeting in a point, the shape of a pointed arch
(the [vesica piscis](https://en.wikipedia.org/wiki/Vesica_piscis)).

The lobes of a layer are all alike, so a place is first turned into one
lobe's slice of the figure and asked about once. For a place $`p`$ at the
distance $`r`$ from the middle, how far it is inside the layer's outline
is

```math
d(p) = \max\Big(R_0 - r,\ \ \rho_1 - \lvert p - c_1\rvert,\ \ \rho_2 - \lvert p - c_2\rvert\Big)
```

Here $`R_0`$ is the size of the round body, $`c_1`$ and $`\rho_1`$ are
the middle and size of the disc that bounds the pointed lobe on the far
side of its axis from $`p`$, and $`c_2`$ and $`\rho_2`$ are those of the
round lobe. Each term is how far inside one disc the place is, and the
greatest of them is how far inside the three together. For example, a
place 2 tiles inside the body and outside both lobes has $`d = 2`$.

The outline is the band $`0 \le d < 1`$, the first tile in, and a second
line is drawn further in where the layer is broad enough. Both follow every
lobe, because both are bands of the one number $`d`$. This is the banding
of a distance measure that the medallions use, applied to discs.

The first rug's medallion was a single rose curve, and its layers were the
same flower drawn smaller. It read as a child's drawing of a flower. A
woven medallion has lobes of two kinds by turns, with each layer turned
half a lobe from the last so that the points of one show between the
points of the next, and the layered figure is built to give that.

##### The field: packing circles

The field is filled by the loop of Wong, Zongker and Salesin
("[Computer-generated floral ornament](https://doi.org/10.1145/280814.280948)",
SIGGRAPH 1998), which grows ornament into whatever space is empty. Find the
largest empty circle left in the field, put a motif in it, and repeat until
what is left is too small. The room at every tile is kept in a grid: how
large a circle about that tile would touch the border, the medallion, a
corner piece or a circle placed so far. Each new circle only lowers the
room near it, so the grid is updated and never rebuilt.

Two changes were made to the loop. The largest circle is not always taken:
each tile's room is first lessened by a share of its own, up to a fifth,
because with the strict rule every seed filled a field the same way. A
circle is also limited in size, because without a limit the first one
filled the whole of the field beside the medallion.

A circle found this way touches something, most often an earlier circle.
Its stem then starts from that circle's stem and coils the opposite way,
so the two run together where they meet, like two gears. This is how
Hamekasi and Samavati join the scrolls of such patterns
("[Designing Persian floral patterns using circle packing](https://doi.org/10.5220/0003850101350142)",
GRAPP 2012). A stem is an
[Archimedean spiral](https://en.wikipedia.org/wiki/Archimedean_spiral),
which closes in by the same amount on every turn, so its coils stay evenly
spaced.

The first rug threw darts for its flowers and joined each to its nearest
neighbour with a straight stem. Darts leave holes and crowds, and straight
stems make a net where a rug has a vine.

##### Small things are drawn on the grid

A flower's size is how far it reaches from its middle. A flower of a size
under five tiles is a lozenge and a square on one middle. Together they make an eight-pointed star whose edges are the grid's
lines and diagonals, so it is drawn in whole tiles and tiles cut in two,
exactly. A round outline that small comes out as a blot of steps. A flower
under two and a half tiles is a lozenge alone.

A larger flower is a
[rose curve](https://en.wikipedia.org/wiki/Rose_(mathematics)) with a
constant added, so that its petals do not reach the middle. Going round
the middle by the angle $`\theta`$, a flower of size $`R`$ with $`n`$
petals has its edge at the distance

```math
r(\theta) = R\left(0.58 + 0.42\,\left\lvert \cos\frac{n\theta}{2} \right\rvert^{0.6}\right)
```

The edge is $`R`$ from the middle at the tip of a petal and $`0.58R`$ at
the notch between two. The power 0.6 makes a petal round at its tip and
the notch sharp. Without it the outline is a wavy circle.

##### Tones, not parts

The rug's seven numbers are tones and not parts: 1 is every line (the
outlines, the guard lines, the stems), 2 the dark ground, 3 the pale
ground, 4 the petals, 5 the leaves, 6 the shaded half of a leaf and the
ground of the corners, and 7 the hearts of flowers. Every part is made of
several tones, and the same few come back all over the rug, which is what
makes it read as one design. A flower is three tones: its petals, a smaller
flower within them and a heart. The first rug gave each part one number,
and each part came out one flat colour.

The cost is that the rug needs its colours. With two colours every tone
but the field's ground is the second colour, and the border, the medallion
and the corners become solid blocks. The rug starts in sets of eight
colours for this reason.

##### What the size of the floor decides

A figure given as a rule is drawn afresh at whatever size the rug is, and
that is the reason the flowers are not small pictures stamped over the
field. A picture is one size, and a flower drawn in tiles for a rug forty
tiles across is a blot on one two hundred across.

The rule also decides how much there is room to show. A layer under five
or six tiles broad is all outline, so the medallion has one layer where its
points reach under 10 tiles from the middle, two from 10, three from 22
and four from 34. It may have twelve lobes only from a reach of 24, and
has eight below it.

##### A small rug

A floor under 48 tiles on its shorter side has no room for a rug's parts at
their own sizes. Drawn by the rules above they came out cut short: a
corner piece was three tiles of one lobe, the pendants were blots, and the
border's knots fell at uneven steps because its swing did not divide the
side. A small rug is therefore set out by rules of its own, with the same
parts made simpler and each of them whole.

<img src="images/pattern-rug-small.png" width="420" alt="A rug 48 tiles by 36 seen from above: single guard lines, a border of whole lozenges with a star in each corner square, the corners of the field cut off on the diagonal, and a medallion of two layers with small flowers round it">

| Part | On a small rug |
|---|---|
| Guards | single lines |
| Border | lozenges four tiles across, one at the middle of each side and one every four tiles from it, with a square holding a star at each corner. Under 24 tiles the border is a chain of lozenges two tiles across, which divides a side of any length. |
| Medallion | one layer or two, as its reach allows, and no pendants |
| Corners of the field | cut off on the diagonal behind a line, with one lozenge in the corner where there is room |
| Field | scrolls where they fit and small flowers elsewhere, as on a large rug |

The border is counted from the middle of each side and not from the
corner. A side of any length is then its own mirror image with a whole
lozenge at its middle, and what does not divide by four is taken up beside
the corner squares. A lozenge that would run into a corner square is left
out and not cut short. The diagonal that cuts a corner of the field off is
whole tiles and tiles cut in two, so it is exact on the grid.

A rug of 48 tiles or more is untouched by these rules. Every sum is the
same sum, and the numbers drawn from the seed are drawn in the same order,
so a large rug is tile for tile what it was. A test holds six such rugs to
the tiles they had.

Worked through for a rug half as long again as it is broad, the medallion
has three layers on a floor of about 90 tiles on its shorter side and four
from about 130. A square rug needs more, because the medallion is kept to
0.55 of the field's longer way. A rug is therefore best laid 100 tiles or
more across to show all it can. The picture at the head of this section is
240 tiles by 160 and shows all four layers.

The rug is its own mirror image tile for tile. A place and its mirror
image reach the rule by different sums that can differ by a hair, so both
are first put on the same sixth of a tile, where the four samples of a tile
are taken.

A place asks about the frame and the two figures by a few sums each, and
about the scrolls only of its own square of four tiles by four, which are
two or three. Asking every scroll at every place would be hundreds of
them. The code's own measure is about 30 ms for a rug 250 tiles square.

#### Planks

<img src="images/pattern-planks.png" width="420" alt="A floor of boards laid end to end in rows, with the joins of one row falling anywhere against the next">

Planks is a floor of boards laid end to end in rows, with no gap. The
**Size** setting is how broad a board is, in tiles. At the usual size, 2,
a board is 2 tiles broad and 8 to 24 long, and other sizes are in
proportion. The first board of a row is an offcut of any length, as a
carpenter starts a row with what was left of the last, so the joins of one
row fall where they will against the next. Every board has one of eight
numbers, never the number of the board before it in its row.

Wave function collapse can lay a floor of planks too, from a sample of
boards. A board's length is then whatever the sample's windows allow, which
is a few fixed lengths, and the lengths are the whole look of a floor of
planks. Drawing each length from the seed gives any length in the range.

#### Bricks and cobblestone

<img src="images/pattern-bricks.png" width="270" alt="A floor of bricks all alike seen from above, in a half-brick bond with mortar between"> <img src="images/pattern-bricks-bevelled.png" width="270" alt="The same floor seen at an angle with the bricks bevelled: the top of every brick slopes down to the mortar on all four sides"> <img src="images/pattern-cobblestone.png" width="270" alt="A floor of cobblestone seen from above: grey stones of many shapes fitted together, with a tile of dark mortar between them and edges drawn as whole and diagonally cut tiles">

Bricks and cobblestone are a wall or a floor of pieces with mortar between
them (`Masonry` in `pattern.rs`). Bricks are rectangles in courses.
Cobbles are stones of any shape.

The two were one pattern for a while, with one setting between them. That
setting moved the bricks' points about and bent the measure of nearness
from one that makes rectangles to the plain distance. Halfway along it
gave neither: bricks with their corners sheared off at a slant that no
brick is cut at. A wall of bricks and a floor of cobbles are also wanted
in different colours, so each is now a pattern of its own, drawn its own
way.

##### Bricks: courses and joints

A wall of bricks is two sets of lines: the lines between courses, and in
each course the joints between bricks. Write $`s`$ for the **Size**
setting and $`m`$ for the mortar's width, 1 tile or 0. A brick's length
and a course's depth, each with its mortar, are

```math
L = 4s + m, \qquad D = \text{round}(1.5\,s) + m
```

At the usual size of 2 a brick is 8 tiles long and 3 deep before its
mortar.

With both staggers unticked the bricks are all alike. Course $`r`$
begins at the line $`y_r = rD`$, and brick $`k`$ of that course at the
joint $`x_{r,k} = kL - o_r`$, where $`o_r`$ is how far the course is moved
along (see the stagger below). A place belongs to the course whose two
lines it lies between, and in it to the brick whose two joints it lies
between.

##### Bricks: the two staggers

The user asked for two rules (2026-11-24). **Horizontal Stagger**: no
brick's top or bottom edge may start and end where the edge of the brick
over or under it does, so that no two of its corners meet both corners of
that brick. **Vertical Stagger**: the same for the left and right sides of
bricks side by side. Two sliders, **Uneven along** and **Uneven across**,
moved each joint and each line between courses by an amount of its own,
and kept the rules only by chance: a joint moved one way in one course
and the other way in the next could land on the same tile, and every brick
of a course still had the course's top and bottom.

So with either stagger ticked the bricks are laid out course by course
(`Laid` in [core/src/pattern/laid.rs](../core/src/pattern/laid.rs)). A
course's upright joints come from a search that takes a length at random
among those that keep the rules, the usual lengths first, and backs up a
brick when the rest of the course cannot be laid.

- With Horizontal alone every brick is a course deep, so the courses are
  level. No brick is a brick under it end to end, and no upright joint
  stands on one in the course under it; where the bricks are long enough
  the joints keep two tiles off the joints under them.
- With Vertical, every upright joint is shared by two courses, the one it
  is laid in and the next, and the line between them steps a tile up or
  down there. Two bricks side by side meet at a joint shared with the
  course under them, where their bottoms differ, or with the course over
  them, where their tops differ. A brick is a course high, a tile less or
  a tile more. Each course leaves the next room to keep the rules: two
  joints the next will share are no further apart than the longest brick,
  and a brick between two of them is long enough to be split in two.

Bricks are between three fifths and seven fifths of the usual length where
they can be. The bricks were first laid one at a time on the lowest
stretch of what was laid, as a skyline packs rectangles; with both
staggers a stretch that was one brick's top had to be split in two, the
two could not share a top, and the stretches narrowed until a narrow brick
was grown, again and again, into a pillar several courses tall. Laid in
courses, none is. The floor is laid with a margin round it, so a brick the
edge cuts keeps the rules too. Tests lay every size, with and without
mortar, on three floors and twelve seeds, and check every pair of bricks
that touch, and that no brick is taller than its course and a tile.

##### Bricks and cobblestone round a box

A box's four sides are laid as one strip round it (`wrap_box` in
[core/src/pattern/wrapped.rs](../core/src/pattern/wrapped.rs)), so
courses and joints run on round each corner at the same heights. With
level courses each course has a brick at each corner, one block reaching
round onto both faces, its long side on one face and its end (half a
brick) on the next, the other way round in the next course, as a wall's
corners are bonded. With Vertical no joint is laid within two tiles of a
corner, so the brick there runs a few tiles round it. The courses are
counted from the top, so the top course is whole, and fitted to the
box's height so the strip ends level at the bottom too. The top course's
bricks are half a brick deep, as the top of a wall is, and the top face is
laid within them with a tile of mortar round it; the bottom the same.
Cobbles round the sides are a whole number of stones round the box and a
whole number of rows down it, with no row above the top or below the
bottom to leave slivers at the edges, and a stone at a corner is one stone
round it. Each stone is laid as a few rectangles, the largest first, so
that it is one body with its sloping sides as steps round it: laid row by
row, as a face's tiles are, it was a stack of outlined slabs a cell tall,
which read as long flat rectangles. The stones of the top and bottom rows
run on over the edge half a stone deep, and the top and bottom are laid
within them, their stones fitted to the face within its tile of mortar in
the same way. Upright courses, and a box too
small for a brick at each end of a side, keep their faces laid apart.

##### Cobblestone: one point to a square

Cobbles are a Voronoi diagram, as the stepping stones of 7.8 are, with
the points placed differently. The points stand one to a square of a grid,
$`2s + 3 + m`$ tiles a side. Each point is moved from the middle of its
square by up to $`0.4\,u_1`$ of the square along and $`0.4\,u_2`$ across.
Every other row is moved along by half a square, so four stones never
meet at one corner. A cobble is the ground nearer its own point than any
other's.

A point never leaves its square, so the nearest point to a place is one
of the 25 in its own row and the two rows either side, two squares along
each way. Only those are compared. The stepping stones scatter their
points by throwing darts, which needs every point kept in a list and a
search through it. A grid gives the same irregular stones with nothing
kept.

With both settings at 0 the points are a regular grid and the cobbles are
squares in staggered rows, so the pattern starts with both at 60%.

##### Mortar, numbers and stagger

For either pattern the rule also gives how far inside its own outline a
place is, $`h`$. For a brick it is the least of the distances to its four
sides, less half the mortar:

```math
h = \min\big(x - x_{r,k},\; x_{r,k+1} - x,\; y - y_r,\; y_{r+1} - y\big) - \tfrac{m}{2}
```

For a cobble it is the least of the distances $`e_t`$ to the lines half
way to its neighbours' points (the formula in 7.8), less the same half.

A place with $`h \le 0`$ is mortar, which is the ground, 0. That is the
half tile either side of a line, so the mortar is one tile wide. Every
place is first moved by half a tile, so that the tile of mortar is one
whole tile of the grid and not half of one and half of the next. For
example, with a joint at $`x = 9`$, a place a quarter of a tile past it
has $`h = 0.25 - 0.5 = -0.25`$ and is mortar, and a place one tile past it
has $`h = 0.5`$ and is brick. With **Mortar between** off, $`m = 0`$ and
the pieces touch.

Every brick has one of six numbers. Bricks all alike take them odd and
even by turns along a course, so two bricks side by side differ in shade
even with no mortar between them; bricks laid out by the staggers take
a number no brick touching them has. A cobble has one of six too. The
cobbles' points are a grid whose every other row is moved along by half a
square, so counted in half squares along a row a point's neighbours are
two away in its own row and one away in the rows above and below. That
count taken in threes (0, 1, 2) differs between any two neighbours, which
colours the cobbles in three as a honeycomb is coloured, and the seed
makes each three one of two numbers. When the numbers were the seed's
alone, more than half the cobbles touched one of their own number, and
with no mortar the two read as one long stone.

Bricks all alike have each course moved along from the one before by one
share $`t`$ of a brick's length, so that $`o_r = \text{round}(r\,L\,t)`$:
a half is the usual bond, and nothing stacks the bricks in columns. The
panel keeps it at a half; `stagger` in a save or over MCP sets it.
**Courses upright** swaps the two directions, so the courses run up the
floor, and the two staggers are said of the floor as it is seen.

The tiles are then decided from four samples as for every style. A
brick's sides lie on the grid's lines, so every tile of a wall of bricks
is a whole tile. A cobble's sides run at any angle and are drawn as the
nearest run of whole and cut tiles.

##### The bevel of a brick

**Bevelled** uses $`h`$ as a height. It applies to bricks alone, it is on
or off, and it is one cell deep. The top cell of every brick is not laid
full. At its outline the brick stands a cell short of the wall's face,
and one cell in from the outline it is whole, so its top slopes down to
its edge all round. The mortar lies at the foot of the slope, one cell
below the face. The form must be 2 cells or more deep, and a wall one
cell deep is laid flat. The bevel is cut into every flat face, as the
user asked (2026-11-24): the face opposite the top where the form is 3
cells or more deep (`bevel_back_face`, which lays the top cells again
there, turned over), the sides of a form, and all six faces of a box (see
the last part of this section).

The slope is found cell by cell (`lay_tiles`). For each cell of a brick
in the top layer, the brick is asked at the cell's eight corners whether
it reaches that high there. A corner at the bottom of the layer is
reached when $`h \ge 0`$ and a corner at its top when $`h \ge 1`$. The
corners that are reached name the brick, as they do everywhere else in
the program (section 2).

| Corners reached | What is laid |
|---|---|
| all eight | a whole cell |
| the four below and two above | a sloped brick, along a side of the brick |
| the four below and one above | a hipped brick, at a corner of the brick |

This is how the fitter of solid forms chooses a cell's brick (7.1). It is
done by hand here, for one layer, and the solid fitter is not called. A
wall is hundreds of small solids, and that fitter is made for one large
one.

The cells are then joined into the longest bricks that fill the same room
(`joined` in `pattern.rs`). Two bricks join when they are the same shape
and colour, lie end to end with the same extent across, and the shape is
the same all the way along the direction of joining. A sloped brick may
therefore be lengthened along its ridge and not across its slope, which
would change the slope. The top of one brick of the wall comes out as
nine bricks: a sloped one the length of each side, four hipped corners and
a block between them. At the usual size that is 9 bricks where the cells
alone would be 24.

The bevel was once as many cells deep as the player asked. Cobbles had it
too, and each piece could stand a cell or more short of the wall's face.
A cobble's sides run at any angle, and a slope along a side that is not
on the grid or its diagonals came out as a heap of odd single cells.
Deeper bevels and uneven heights read as clutter at one cell to a tile.
What is left is the one case that comes out exactly: a brick, whose sides
are on the grid, with one cell of slope.

##### Grooved planks and sunk mortar

Planks and cobblestone each have one depth of their own. Like the bevel it
is on or off, off to begin with, one cell deep, and cut into the top face
of a form 2 cells or more deep. Both are built only of whole cells and of
ramps as long as a row, which is what the bevel had to be cut down to
before it looked clean.

<img src="images/pattern-planks-grooved.png" width="330" alt="A floor of boards four tiles broad, each row standing one cell proud of the next along a straight line, with one long ramp down to it"> <img src="images/pattern-cobblestone-sunk.png" width="330" alt="A floor of cobblestones standing one cell proud of the mortar between them, with upright sides">

**Grooved** planks: the last row of tiles of every row of boards is one
long ramp down to the next row. Each row of boards then stands a cell
proud of the one beside it along a straight line, as lapped boards do. The
ramps of one board join into a single brick the length of the board. It
needs boards three tiles broad or more, which is a **Size** of 3. At the
usual size a board is two tiles broad, half of it would be ramp, and a
floor of such boards looked ribbed like corrugated iron in its picture, so
it is left flat. A groove of two ramps facing each other was tried first
and takes a narrow board down to a ridge with no level top.

**Mortar sunk**, for cobblestone: the mortar's tiles have no top cell, so
the stones stand a cell proud of the mortar with upright sides. Where a
stone's slanting edge cuts a tile in two, the stone's half keeps its top
cell and the mortar's half does not. It needs mortar to sink. Cobbles
domed, or bevelled as bricks are, were not brought back, because a slope
along a side at any angle is a spray of single wedges.

#### Colours by feature

<img src="images/pattern-medallions-two-colours.png" width="320" alt="A floor of medallions with two colours chosen: the whole pattern is in the second colour on a ground of the first"> <img src="images/pattern-medallions-five-colours.png" width="320" alt="The same floor with five colours chosen: each of the four figures of the repeat has a colour of its own">

A pattern numbers its parts and not its colours. 0 is the ground, and each
number from 1 to 7 is one feature of the pattern: one of the four figures
of a medallions repeat, one of a rug's tones, one shade of brick or cobble. The
player chooses how many colours there are, up to eight, and `colour_of`
decides which colour a number takes. With $`s`$ for a brick's number and
$`N`$ for the number of colours, counting the colours from 0,

```math
c(s, N) = \begin{cases} 0 & \text{if } s = 0 \text{ or } N \le 1 \\ 1 + \big((s - 1) \bmod (N - 1)\big) & \text{otherwise} \end{cases}
```

The ground has the first colour to itself. The features share the other
colours out in turn, and go round again when there are more features than
colours. For example, with $`N = 4`$ the features 1 to 7 take the colours
1, 2, 3, 1, 2, 3, 1.

Two colours therefore give the whole pattern in one colour on the other,
and every colour added picks one more feature out, until each has its own.
The two pictures above are one floor of medallions, which has four
features, with two colours and with five.

The first rule went round all the colours, the ground's among them. With
fewer colours than features it painted some feature the colour of the
ground, and that feature vanished from the pattern. Keeping the first
colour for the ground prevents that at any number of colours.

Planks and stepping stones have no ground. A board or a stone numbered 0
takes the first colour by the same formula, and the other numbers share the
rest. The colour sets these two start in are shades of one material, so the
first colour is one more shade among them. For bricks and cobblestone the
ground is the mortar.

#### The edge: the form's own

A pattern colours a form and does not reshape it. The floor is fitted
exactly as it is with no pattern, so its outline and its figures for
closeness are the same either way.

Along a slanting edge that fit lays sloped bricks up to twenty cells long.
A sloped brick is one colour, and each takes the pattern's colour at the
middle of its solid half. The floor was once fitted with no brick longer
than five cells, so that the edge's bricks were small enough to carry the
pattern. That changed the form: on a band 20 cells wide curving through a
third of a turn, 1.5% of its area was amiss with bricks of five cells
against 0.6% with the fit's own. A form whose outline moved when a pattern
was chosen was the worse fault, and the limit was taken out.

A sloped brick whose two sides share a divisor is also taken apart into
that many smaller sloped bricks of the same slope, over a staircase of
whole cells. A triangle 4 cells by 2 becomes two of 2 by 1 and two whole
cells, and one of 5 by 3 has no smaller and stays as it is. The surface is
the same either way, since the small bricks' sloped sides are the large
one's laid end to end, and the whole cells take the pattern like any
others.

Each sloped brick that remains is then coloured by the pattern. It takes
the number the pattern has at the middle of its solid half, a third of the
way in from its square corner, unless that place is within the border.
Left plain, the edge of a pattern with no border was a row of bare
triangles.

#### Forms that are not flat all over, and the sides of a box

<img src="images/pattern-rounded-disc.png" width="330" alt="A disc with a rounded rim laid as medallions: the pattern covers the flat top, and the sloped bricks of the rim are in the plain ground colour"> <img src="images/pattern-box-sides.png" width="330" alt="A box 60 cells by 44 and 24 tall laid as bricks: bevelled bricks on its top face, and the same bricks laid flat on its sides">

A tile pattern is tiles pushed straight through a form, so it can be laid
wherever the form is whole bricks from one face to the other. Two passes
over the finished bricks use that, after the form has been fitted, and
only at brick size 1 (`pattern_flat_faces` and `pattern_side_faces` in
[core/src/spec.rs](../core/src/spec.rs)).

The first is for a form that is not flat all over, such as a disc with a
rounded rim or a round tube broad enough to have a flat top. The bricks
are looked at along each of the three axes in turn. A column of cells is
flat if unsloped bricks fill it from the form's lowest cell to its
highest along that axis. The axis with the most flat columns is chosen,
and fewer than 16 of them is a seam and not a face. The bricks of those
columns are taken out and the pattern is laid in their place
(`lay_mosaic_on` in `pattern.rs`), and a brick that lies partly in them is
cut down to the columns that are not flat. Everything else, which is the
sloped bricks of the rim and whatever lies over or under them, stays as
it was fitted, in the ground colour.

The pattern is not wrapped onto the curved part. That was built and taken
out again. Each form was given a sheet to lay the pattern on (a dome seen
from its pole, a turned profile and a tube as rings), its bricks were kept
exactly as fitted, and each took the pattern's colour at its place. A
sloped brick is one colour, and a curved form's bricks are large and
stretched: a sphere's are corner pieces 2 cells by 3 by 10, whose sides
share no divisor and so cannot be cut into smaller bricks of the same
slope. The pattern's lines then fell on brick edges that do not follow
them. Courses of bricks on a dome came out as rows of saw teeth, a rug as
fragments, and a torus could not be read at all. Making the pattern's
tile as large as the bricks (4 cells on a dome 60 in radius) left room for
six courses and no rug. Cutting the surface into bricks one cell across
would carry the lines, at many times the bricks and at the cost of the
smooth fit the sloped bricks are there for.

A patterned form's figure for how closely it is fitted is that of its
bricks before the pattern, wherever the pattern only colours them. The
two halves of a tile cut in two fill the cell between them, but places
that fall on the face the halves share were counted as amiss, and a
patterned disc read a few percent further from its form than the same
disc plain. A bevel, grooves and sunk mortar do change what the bricks
fill, and those forms are measured as they are built.

The second pass is for the sides of a box. Tiles pushed through a form
show on its sides only as their ends, which are stripes. On a floor a
cell or two deep that is all a side is. On a box with some height the
sides are faces of their own. A side is taken as a face when the form's
outermost layer of cells that way is whole bricks open to the air over at
least half the form's length each way, and over at least 4 cells. That
layer is taken off and the pattern is laid there one cell deep, seen from
that side. The form must be 6 cells or more through, because the top and
bottom cells are left to the pattern that runs through it, so that a
side does not overwrite the top face's own edge. A cell in a corner, open
two ways, goes to whichever side is taken first.

A box has four such sides and a disc has none. A disc's rim is a curve,
and the short flat steps a curve is built of each passed a simpler test,
which made the rim a patchwork. Which cells are open to the air is asked
of a grid with one entry for every cell of the form's box. A form whose
box is over $`2^{26}`$ cells keeps its sides as they are.

A **Cube** is not given that second pass. A box, solid or hollow and
closed all round, is built again as a core one cell in from every face, in
the ground colour, and over it a shell one cell deep, each of its six
faces laid with the pattern over its whole area (`shell_box` in
[core/src/spec/faces.rs](../core/src/spec/faces.rs)). The top and bottom
are laid first, and a cell of an edge or a corner is the first face's.
All six start the pattern at the box's lowest corner, so a course meets
itself round an edge. What the shell holds depends on the pattern's
depth: flat, the pattern as it is, mortar and all; with the mortar sunk,
the bricks or stones alone, so the core shows a cell down in the gaps;
bevelled, the bricks' bevelled tops alone, with the core at their foot.

The second pass on a box left two faults. Tiles cut along a diagonal run
through the box as two sloped bricks its whole height. A side cannot be
laid over a sloped brick, so on cobblestone without mortar, whose stones
meet in cut tiles, each side showed several thin lines of one colour from
top to bottom (the user, 2026-11-24). And a closed hollow box was fitted
as a floor, a frame and a lid, so the pattern was pushed through one pair
of its walls over the frame alone, and those two faces had a square of
plain ground in the middle over the hollow. A hollow box whose walls are
one cell thick has no room for a core, and keeps the second pass.

#### Why not wave function collapse for the tile patterns

Wave function collapse was built and used for the first tile patterns, and
then replaced, and its solver has since been removed. It learned which tiles may sit side by
side from a small sample picture, whose every small window became a tile,
and filled the floor so that neighbouring tiles agreed. The first styles were
small sample pictures of repeated motifs, and the solver strewed each
sample's motifs over the floor.

The method knows only what may sit beside what, a few tiles across, and the
faults of its floors follow from that.

- The floors were even and aimless. A sampled floor looks the same
  everywhere, where a drawn one has a middle and is its own mirror image.
- A rug could not be made. Tried for a rug's field, the method gave the
  rug its scattered small motifs, which is a plain rug. What makes a rug
  look like one is a few large figures that govern the whole of it, and a
  rule a few tiles across places no such figure.
- Lengths cannot vary freely. A board in a floor of planks has one of the
  few lengths the sample's windows allow.

The drawn rules work the other way. They start from the large figures and
work down to the tile, so the middle, the symmetry and the sizes are
decided first. The sampled styles, their samples and the solver were
removed.

### 7.10 Trees, bushes and flowers

A plant is one solid, fitted cell by cell (section 7.1) and coloured part
by part ([core/src/tree.rs](../core/src/tree.rs)). The solid is the union
of several thousand simple parts: tapered round branches, the eight-sided
lengths of a palm's trunk, and balls of leaves. There are four trees (a
pine, a palm, an oak and a beech), three bushes (a boxwood, a hedge of it
and a hydrangea), four flowers (a peony, a sunflower, a tulip and
petunias) and a stand of reeds, with more of each added since, and a
single flower head on its own. Each is grown by a method of its own,
because they differ in how they grow and a single rule general enough for
all of them describes none of them closely. The trees come first below,
and the bushes and flowers after them reuse their parts.

<img src="images/tree-pine.png" width="330" alt="A spruce in bricks: a straight brown trunk with tiers of drooping green boughs that shorten to a single pointed leader, with gaps between the tiers"> <img src="images/tree-palm.png" width="330" alt="A coconut palm in bricks: a slender ringed trunk that leans and curves upright, a crown of arching fronds with rows of hanging leaflets, and coconuts under the crown">

<img src="images/tree-oak.png" width="420" alt="An oak in bricks: a short thick trunk flared at the foot, dividing into heavy crooked limbs that spread wide, with clumps of leaves at the ends of the branches and sky between them">

#### Why three methods

The standard model of a tree is Weber and Penn's
([Creation and rendering of realistic trees](https://courses.cs.duke.edu/fall02/cps124/resources/p119-weber.pdf),
1995): one recursive rule in which every level of branching has some forty
numbers. It was the starting point here, and two of its devices are used
as they stand: a branch angle that changes with height, and a pull upwards
on the ends of branches. The whole model was not taken. Its numbers
describe a tree's statistics, and at this size a tree is recognised by its
structure. A spruce is its separate tiers, a palm is one crown on one
stem, and an oak is a few heavy limbs. Each of those is easier to build
directly than to coax out of forty numbers per level.

Builders of brick trees work the same way. A brick spruce is built as
stacked rings of leaves, each drooping over the one below, and
[its builder notes](https://fullplatebuilds.com/2018/04/14/spruce-tutorial/)
that the lowest ring sets the shape of the whole tree. A brick palm is a
segmented trunk with about twenty fronds, the lowest of them hanging
([palm tutorial](https://fullplatebuilds.com/2018/11/21/palm-tree-tutorial/)).
Voxel generators that are public use rules of the same kind: tier by tier
for a spruce, and balls of leaves at the ends of branches for an oak.

#### The pine

The pine is a spruce or fir, the Christmas tree. It is built tier by tier
from four facts about a spruce's boughs
([Norway spruce](https://en.wikipedia.org/wiki/Picea_abies);
[its crown architecture, measured](https://bioresources.cnr.ncsu.edu/resources/crown-architecture-and-structural-development-of-young-norway-spruce-trees-picea-abies-karst-a-basis-for-more-realistic-growth-modelling/)).

The boughs come in tiers with air between them, one tier for each year's
growth, four to seven boughs to a tier. Each tier is turned by a random
angle from the one below. The tiers are closer together towards the top.
With $`u`$ running from 0 at the lowest tier to 1 at the highest, a tier
stands at the share

```math
h(u) = 0.55\,u + 0.45\left(1 - (1 - u)^{1.7}\right)
```

of the way from the lowest bough to the leader.

The boughs shorten to the top, which makes the cone, and the lowest tiers
are drawn in a little, as they are on a tree whose lowest boughs are
shaded. A tier's boughs are the length

```math
L(u) = R\,\frac{s(u)}{\max s}, \qquad s(u) = \left(0.9\,(1 - u)^{0.9} + 0.1\right)\left(0.84 + 0.16\,\min(1,\ u / 0.12)\right)
```

where $`R`$ is the spread asked for. One bough of each tier has the full
length and the others 84 to 100% of it.

The angle changes with height. A bough leaves the stem at the angle
$`e_0`$ above level, sags on the way out by an amount $`g`$ that the
**Droop** setting $`d`$ scales, and turns up again at its tip by $`t`$.
At the share $`x`$ of the way along it, it climbs at

```math
e(x) = e_0 - 2g\,x + (2g + t)\,x^3, \qquad e_0 = -0.2 + 0.95\,u^{1.4} - 0.22\,d\,(1 - u)
```

radians, with $`g = 0.55\,d\,(1 - 0.7u)`$ and $`t = 0.5 - 0.2u`$. The
lowest boughs therefore leave the stem pointing 20 degrees down, hang
lower still half way out and end level, and the highest climb at 40
degrees. The S of each bough is what separates a spruce from a cone.

A bough is a flat spray. It carries a pair of side shoots every 2.3
cells, angled forward and hanging a little, longest a quarter of the way
out. Long side shoots carry short shoots of their own. Near the stem the
bough is bare wood, more of it the lower the bough.

The needles are not built one by one. A side shoot with its needles is a
round cone a little over two cells thick. That is the thinnest a part can
be and still be built at any angle: a thinner one fills less than half of
some of the cells it passes through, and the fitter leaves those cells
empty.

Between the tiers a full tree has a few shorter boughs, and the leader
stands above the top tier with two small whorls of climbing shoots.

<img src="images/tree-pine-snow.png" width="640" alt="Close view of a pine's boughs in the snowy set of colours: the tops of the boughs white, their undersides green, the trunk showing between the tiers">

#### The palm

The palm is a coconut palm
([*Cocos nucifera*](https://www3.ctahr.hawaii.edu/gsp/doc/Forestry/Little_Skolmen_CFT/CFT_Cocos_nucifera.pdf)).
It has one level of structure, a stem and a crown, and both are placed by
rule.

The trunk leans from its foot and curves back to upright, as a palm does
that has grown towards the light. At the share $`t`$ of its height
$`H`$, its middle stands

```math
x(t) = \frac{a\,H}{2.7}\left(1 - (1 - t)^{2.7}\right)
```

to one side of its foot, where $`a`$ is the slope at the foot, set by
**Lean** up to 0.85. The slope is $`a\,(1 - t)^{1.7}`$, which is steepest
at the foot and zero at the top. The trunk swells slightly at the foot, by
0.3 of its thickness, and tapers by a fifth from foot to crown; a coconut
palm's trunk is "slender and slightly swollen at the base"
([World Agroforestry](https://apps.worldagroforestry.org/treedb/AFTPDFS/Cocos_nucifera.PDF)).
A date palm swells by three quarters of its thickness, as every palm did
before 2026-11-18: made a near column, it looked worse to the user on the
pictures.

The trunk is eight-sided. Its section is taken level and not square to the
lean, so four of its eight faces lie on the grid's own planes at any lean
and the other four are 45 degree ramps. The distance from a point to a
length of trunk whose middle is at $`c`$ and whose faces are $`r`$ from
it is

```math
f = \sigma\left(\max\left(|q_x|,\ |q_y|,\ \frac{|q_x| + |q_y|}{\sqrt 2}\right) - r\right), \qquad q = p - c
```

with $`c`$ and $`r`$ taken at the point's own height. The factor
$`\sigma = 1 / \sqrt{1 + m^2 + w^2}`$, for a length that leans at the
slope $`m`$ and widens at the rate $`w`$, keeps $`f`$ from exceeding the
true distance (section 5). The trunk is a stack of such lengths, each a
few cells tall and a little wider at its top than the next is at its
foot. That step is a ring, and its top cell is a darker colour: the scar a
fallen frond leaves.

The fronds are set round the top of the trunk by the golden angle, each
137.5 degrees from the last, which is how a coconut palm sets them and the
turn that never puts one leaf directly over another
([Vogel's model](https://en.wikipedia.org/wiki/Golden_angle)). The
frond numbered $`i`$ of $`n`$ has the age $`\alpha = i / (n - 1)`$. It
leaves the crown at the angle $`\theta_0`$ from upright and has turned
over by a further $`\beta`$ at its tip:

```math
\theta(x) = \theta_0 + \beta\,x^{1.7}, \qquad \theta_0 = 0.12 + 1.32\,\alpha^{0.85}, \qquad \beta = 0.75 + 0.95\,\alpha
```

in radians, at the share $`x`$ of the way along it. The youngest fronds
stand nearly upright and arch a little. The oldest leave the crown below
level and hang. The bend grows towards the tip, so every frond's tip
droops.

A frond is pinnate. Its rib carries a pair of leaflets every three cells
from a fifth of the way along. The leaflets are shortest at the two ends
of the rib, are held out to the side on a young frond and hang on an old
one, and each bends down half way along its length.

<img src="images/tree-palm-crown.png" width="640" alt="Close view of a palm's crown: each frond a pale rib with a row of narrow leaflets hanging from each side, the trunk below it in ringed eight-sided lengths">

#### The oak

The oak is an open-grown English or white oak: a short thick trunk that
divides low down into a few heavy limbs, and a crown as wide as the tree
is tall ([white oak](https://en.wikipedia.org/wiki/Quercus_alba)). Above
the trunk it has no leading stem, so it is the one tree here grown by a
recursive rule. The rule is one fork, applied until the branches are
twigs.

A limb of radius $`r`$ runs a length of about $`6.2\,r^{0.62}`$ and
divides in two. The two share its cross-section by Leonardo da Vinci's
rule: a share $`q`$, drawn between 0.52 and 0.86, carries on and the rest
turns aside, so

```math
r_1 = r\sqrt{q}, \qquad r_2 = r\sqrt{1 - q}, \qquad r_1^2 + r_2^2 = r^2
```

Measured trees keep the rule with an exponent between 1.8 and 2.3
([Eloy 2011](https://arxiv.org/abs/1105.2591)), and 2 is used. A share
near 0.5 is an even fork and a share near 0.86 is a small side branch off
a limb that carries on, so one rule gives both. The side branch turns
aside by 35 to 65 degrees and the limb turns the other way by less, in
proportion to what it gave up. Each fork is turned by the golden angle
about the limb from the fork before, which fills the crown in all round.
The trunk divides the same way into two to seven limbs.

Between forks a limb's direction $`v`$ is changed twice by

```math
v \leftarrow \frac{v + 0.44\,k\,\xi + \left(0.36\,w\,o - 0.1\,w\,z + 0.15\,(1 - w)^2\,z\right)}{\lVert\,\cdot\,\rVert}
```

where $`\xi`$ is a random direction and $`k`$ the **Gnarl** setting,
$`w = r / r_\text{trunk}`$ is how heavy the limb is, $`o`$ points level
away from the trunk and $`z`$ points up. A heavy limb is drawn outwards
and sags. A thin one turns up to the light. The result is limbs that
strike out wide, then climb at their ends.

A branch thinner than one cell is not built. It ends in leaves.

The crown has to fill a dome of the height and spread asked for, and no
rule gives the reach of a crooked limb before it is grown. The branches
are therefore grown twice from the same random numbers. The first growth
is at no particular size and only measures how far the branches reach.
The second is at the size that puts six sevenths of the branch ends
within nine tenths of the dome's width, and it is held in: a branch
nearer the outline than 0.7 of the way from the dome's heart is turned
back along it. A last small stretch brings the furthest end exactly to
the dome. Growing once and stretching the result was tried first. One
long limb then set the size of the whole crown, and the rest of it
huddled round the trunk.

The leaves are at the ends of the branches and nowhere else, so the crown
is separate masses with sky between them and the limbs show from below. A
branch that ends is carried on for three lengths as a spray too thin to
build, and at each length there is a tuft: one flattened ball of leaves
and two smaller ones beside it. A ball of leaves is itself built as a
smaller ball with many small balls, each two or three cells across,
standing out of it all over. The small balls are clusters of leaves and
the gaps between them are the hollows.

<img src="images/tree-oak-limbs.png" width="640" alt="Close view under an oak's crown: the trunk dividing into thick limbs that run out level and fork, with lumpy masses of leaves, light on top and dark underneath, at the ends of the branches">

The first leaves were smooth balls with smooth noise added to their
distance, which is the usual way to roughen a surface. It looked much the
same and took four times as long. Noise steepens a distance function, so
every value had to be more than halved to stay an underestimate (section
5), and the fitter then sampled a shell of cells twice as deep, working
the noise out at each sample. A union of balls is an exact distance and
needs no such allowance.

[Space colonisation](https://algorithmicbotany.org/papers/colonization.egwnp2007.pdf)
(Runions, Lane and Prusinkiewicz 2007) was the other candidate for the
oak. It scatters points through the crown and grows branches towards
them, and it gives fine irregular broadleaf crowns. It was not taken for
two reasons. Its branches are one node spacing thick everywhere, and a
tree in bricks needs a few heavy limbs several cells thick, which a rule
that divides a limb's cross-section gives by construction. And each point
influences every branch near it, so changing one setting grows a
different tree. Here a seed is one skeleton, and the height, spread and
foliage can be changed while the tree stays recognisably itself.

#### The beech, and bare trees

<img src="images/tree-beech.png" width="330" alt="A beech in bricks: a smooth grey trunk carrying on up through a tall, dense crown of flat layers of leaves"> <img src="images/tree-beech-bare.png" width="330" alt="The same beech bare: the grey trunk and limbs ending in many short forking twigs">

A beech is the oak's rule with other numbers
([*Fagus sylvatica*](https://plants.ces.ncsu.edu/plants/fagus-sylvatica/common-name/european-beech)).
Its smooth grey trunk carries on up through the crown as the thickest
limb, where an oak's ends at the first fork. Its limbs wander half as
much, are not pulled down, and leave the trunk at 43 to 63 degrees. Its
crown is an oval about three quarters as wide as the tree is tall, widest
a third of the way up. Its tufts of leaves are flatter, and branches up to
three cells thick carry them, where only an oak's thinnest do, so the
crown closes. The numbers are the `Habit` of each tree in
[core/src/tree.rs](../core/src/tree.rs).

**Bare** takes the leaves off an oak or a beech. A tree in leaf ends its
branches where they are one cell thick, and the leaves hide the stop.
Bare, each stop would be a stump. Every branch end is therefore carried
on in twigs: a shoot that forks into two shorter ones, and those again,
two forks deep on an oak and three on a beech, where a beech also carries
its shoot straight on between the two. A twig cannot be thinner than a
branch end, one cell being the least that is built, so twigs are told from
branches by their number and shortness. A beech's are many, straight and
close-angled, and an oak's fewer and crooked. The skeleton under them is
the tree's own: the same seed bare and in leaf is the same tree, limb for
limb.

#### Ivy and vines

An oak, a beech, a birch or a Scots pine may carry ivy, and a kapok
vines: the plant's **Ivy** (or **Vines**) box, in
[core/src/tree/climber.rs](../core/src/tree/climber.rs). Common ivy,
[*Hedera helix*](https://en.wikipedia.org/wiki/Hedera_helix), roots into
bark and climbs most broadleaf trees of Europe's woods and many conifers,
and an old oak clad in it is the usual picture of it. The weeping willow
is left out because its curtains hang to the ground round its trunk, so
ivy on it would not be seen. The Japanese cherry is a garden tree kept
clear. A spruce's boughs and a cypress's foliage reach the ground. Palms,
cacti and succulents grow where ivy does not. A rainforest's tall trees
carry [lianas](https://en.wikipedia.org/wiki/Liana), woody climbers rooted
in the ground that climb to the canopy and hang from it; palms rarely do,
having no limbs to run out on.

The box shows only on a tree big enough for it: ivy on one 40 tall or
more whose trunk is at least four cells across at its foot, and vines on
a kapok 70 tall or more. A patch of ivy is two or three cells thick, and
on a trunk three cells across (a birch's at any height, unless widened)
it doubled the trunk's width. The trunk's width is worked out by the
rule the trunk is grown by (`broadleaf::trunk_girth`), without growing
it, so the panel can ask every frame. A box ticked on a tree then made
too small is unticked as the tree is built, with a note saying why,
which stays until the plant's kind, height or trunk changes.

Ivy is grown after the tree, from its skeleton and from numbers of its
own, so a tree with the box unticked is the tree it was, part for part.
Three to eight strands climb the trunk, one for every three cells round
it, each to between 0.45 and 1.05 of its height, wandering a little round
it. At each step of 1.4 to 2.2 cells the bark is found by walking out
from the trunk's middle, a quarter cell at a time, until the distance of
the tree's wood (the exact distance of its trunk's and limbs' parts) is
above 0. A stem 1.2 cells thick is laid along the bark, and a patch of
leaves is set there 90 times in 100 at the foot, fewer higher up. A patch
is a flattened ball 1.8 to 2.6 cells thick, 3.2 to 6 tall and up to 5.6
wide, lying against the bark with its middle three fifths of its
thickness out, so its inner side is two fifths into the wood. So every
patch touches the bark and none floats, and none is deeper in the bark
than that: a brick takes the colour of the part it is deepest in, so a
cell deeper than two fifths of a patch is bark. A patch is held to what a
trunk of its radius stays under, so its edges lie against the bark. It
lies square to the bark, the way the wood's distance grows fastest, so
that on a flared foot or a root it lies along the slope (stood upright,
its top stood off the bark there). Some strands go on up the main limbs,
on their tops and sides, but not where a limb is still within the trunk's
top, a crotch between limbs where ivy would be hidden. Its leaves are lit
where open sky is just over them and dark under a patch's overhang, on a
finer pattern than a crown's, since an ivy leaf is a cell and a crown's
cluster three.

Three rules keep every cell of ivy at the surface, with open air within
two cells of it, and joined to the wood. No patch, nor the spray standing
out from it, stands more than 1.75 cells off the wood: a cell at the bark
has its middle up to a quarter cell into it, and the cell two out from it
is filled when the leaves reach over that one's middle; patches drawn up
to 2.1 cells off, and sprays to 2.7, buried the leaves under them where
several lay over each other. No patch or stem is laid where the bark is
closed in, where the wood comes within 1.6 cells of a point 2.5 out from
it, straight out or leant 45 degrees up or to a side (2.0 or more off a
trunk's side): in a crotch, between roots, or under a limb leaving just
over it, ivy fills the space to the other wood and buries itself. And
none is laid among the crown's leaves: a strand up a trunk that carries on
up through the crown (a birch's) lays nothing where leaves come within 1.5
cells of a point 1.5 out from the bark, and a run along a limb stops
there, since the leaves take the cells round the limb and ivy among
them touches no wood, or is buried in them. At the start (growth 50 and
under) it stops for good; grown on, it lays nothing while covered and
goes on to the open bark beyond.

Vines follow a liana's growth round the tree's own trunk and limbs: two
or three stems up the trunk's low y side, which the kapok's buttresses
leave clear, each with a thinner one twined round it; along the main
limbs that run out, leafy where they reach the light; and stems hanging
from under the limbs to a quarter to three fifths of the tree's height,
straight with leaves at their ends, or in loops between two places. The
runs and the stems up the trunk lay nothing where the crown's leaves
cover them, by the same rule as ivy's, and go on past (a kapok's leaves
lie over its limbs, and the places to hang from are under them). A
hanging stem hangs clear of the tree, half a cell off every leaf and,
away from its place, off the wood: one that would pass through the crown
or a limb below, or meet a buttress, ends over it with its leaves, one
whose place is among the leaves is not hung, and a loop that would pass
through the tree (between limbs on either side of the trunk its chord
went through it) hangs straight instead. Stems hanging from among the
leaves were cut off from the limb by them, and hung floating, 40 cells
long on a kapok 150 tall. A hanging stem's radius is 0.85: the fit gives
a stem a cell at every height only from 0.8, where a quarter of it, run
down between four cells, is over half a cell; at 0.6 the end of one hung
cut off from it.

With the box ticked, a slider sets how far the ivy has grown (**Ivy
growth**) or how long the vines are (**Vine length**), the tree's
`growth`, 0 to 100. Ivy takes years to climb a tree, a few strands at the
foot of a young one and a coat over the trunk and the lower limbs of an
old one, and a liana's runs and hanging stems lengthen as it grows. At
50, where it starts, the tree is what the box grew before the slider,
as near as the rules above leave it (pinned in `core/tests/pinned.rs`;
the pins were taken anew when those rules came, on 2026-11-22, and moved
every tree with ivy or vines a little). The ivy of 50 is
grown at every value, from the same numbers in the same order, so moving
the slider changes how much of it there is and not which ivy it is.
Under 50 it is laid only up to a height that falls from over the highest
it can reach (the fork, or three quarters along a main limb) to a tenth
of that at 0: some of the same strands, a few at the foot of the trunk.
Over 50 it grows on after, from the numbers that follow: each strand
that stopped short climbs on towards the fork, half as many strands
again climb between them, the runs along the limbs run on to three
quarters of a limb, passing under the leaves that stopped them at the
start (one stopped goes on from there by as much more as it has grown,
so it creeps rather than leaps), the limbs not climbed are taken, every
one at 100, and a second run climbs each climbed limb's other side, from
nothing at 50 to three quarters along at 100. Before, a run stopped for
good at the first leaves over its limb, 17 to 35 cells along, and an
oak's ivy seemed to end at the top of its trunk (an oak 110 tall, seed
3, at 100: 224 cells out along the limbs; now 1,159). The patches grown on are closer together and more often, and a
little flatter, since a coat of patches as thick as lone ones buries its
own leaves. Growing on also keeps clear of the trunk's girth (and up to
two cells more) where a limb leaves it, and of the first stretch of a
limb rising from an oak's fork, where the crotches between all the limbs
would fill. Vines are grown the same way: under 50 the runs are laid part
of the way (three tenths at 0) and the stems hang shorter (a quarter as
far at 0); over 50 the runs run on to nearly the limbs' ends and the
stems hang further, to 2 cells over the ground at 100, a hanging stem
thickening from 0.85 to 1.0 (a liana thickens as it grows). Whether a
stem hangs straight or in a loop does not change the numbers drawn for
the stems after it. A test holds the ivy's cells and the vines' stems to
rising from 0 to 50 to 100, every cell still climbing the wood
(`tree::tests_climber`).

They are one solid with the tree and fitted with it at the closest fit,
so their outline is as exact as the leaves', and no brick of them shares
a cell with one of the tree. Their colours are four numbers past a tree's
eight (`IVY_STEM` to `IVY_LIGHT`). The kinds that carry them have twelve
colours in each set: an oak's eight are all in use, and ivy, evergreen,
is green on an oak in its autumn gold. A set of eight, a player's own,
paints them by going round (`pattern::colour_of`): the stems as a leaf
and the leaves as the tree's own three greens. A test holds every cell of
ivy or vines to being joined to the wood (a birch's black marks are
wood too) through cells of them, within two cells of open air, and in no
cell another brick fills (`tree::tests_climber`), among them the three
trees found failing at the start: a kapok 150 tall at seed 18, whose
leaves at a hanging stem's end were cut off from it, and a beech and a
thin birch with a cell of ivy buried. A sweep of 51 trees of every kind
at growth 0, 25, 50, 75 and 100, run while the rules were made and not
kept as a test, found 40 of its 255 builds failing before them and none
of some 2,000 after.

#### The bushes

<img src="images/plant-boxwood.png" width="330" alt="A boxwood bush in bricks: a dense rounded mound of lumpy green foliage, lighter on top, on several short stems">

A boxwood is a dense rounded evergreen, about as tall as it is wide, on
several stems ([*Buxus sempervirens*](https://plants.ces.ncsu.edu/plants/buxus-sempervirens/)).
Its stems are grown by forks, as an oak's limbs are, three forks deep,
each from its own place in the ground. Its leaves are not left to the ends
of the branches as an oak's are, because a boxwood has no sky in it. Tufts
of leaves are set all over a dome instead, a golden angle apart: the tuft
numbered $`n`$ of $`N`$ stands at the height $`1 - 2(n + \tfrac12)/N`$
of the dome and at the angle $`n \cdot 137.5^\circ`$ round it, which
covers a ball evenly. Each tuft is pushed in a little by a random amount
that **Looseness** scales, and the lowest seventh of the dome is left open
so the stems show at the foot. That gives the lumpy, layered outline of a
shrub left to grow. Builders of brick bushes get the same effect by
turning each layer of leaves against the one below
([leafy bush tutorial](https://fullplatebuilds.com/2018/12/07/leafy-bush-tutorial/)).

A hedge is the boxwood clipped to a wall. It is a kind of its own and
not a setting of the boxwood, because a bush is round and has a number of
stems, and a hedge has a length and is a row of plants. Its outline is a
long box, a little narrower at the top than at the foot, which is the
"batter" a hedge is clipped to so that light reaches its base
([pruning hedges](https://www.rhs.org.uk/plants/types/hedges/pruning-hedges)).
The same tufts of leaves are set over the top, the two sides and the two
ends in rows, each row half a step along from the last, and each tuft is
set back by a random amount that **Looseness** scales: at none the hedge
is freshly clipped, at full it has grown out. The inside is filled, and
each plant of the row shows two or three stems under the leaves. A hedge follows a line. Its points are joined by the smooth curve a spline
has (section 4), closed into a ring if asked, and bent further by any
points added to it. The hedge is grown straight, as long as the line, and
then laid along it: a part that was $`s`$ along the straight hedge and
$`t`$ to one side of its middle goes to the place $`s`$ along the line and
$`t`$ to the side of it there. Each ball and branch is moved whole and none
is sheared, so the tufts on the outside of a bend stand a little apart and
those on the inside crowd. Laid along a straight line, a hedge is part for
part the hedge it was before it could bend. Reeds stand along a line the
same way.

With **Sharp corners at its dots** the line runs straight from point to
point. A straight hedge laid round a corner opens on the outside like a
hinge, so a round post of the same tufts stands in each corner and closes
it. Reeds inside a closed line fill it: each stem is thrown into the
line's box until it lands inside.

The line has a length of its own. At first the length was the thickness
times a number, so making a hedge thicker made it longer too: a hedge 240
long made 160 thick became 1,600 long and three quarters of a million
bricks, and each step back took seconds.

**Berries** puts small balls of another colour number just proud of the
tufts of a boxwood or a hedge. A box has no berries: its fruit is a small
brown capsule
([*Buxus sempervirens*](https://plants.ces.ncsu.edu/plants/buxus-sempervirens/)).
These are a holly's or a cotoneaster's, offered because a hedge in berry
is wanted in a build.

A hydrangea is a mophead
([*Hydrangea macrophylla*](https://plants.ces.ncsu.edu/plants/hydrangea-macrophylla/)):
a rounded shrub of broad leaves with large domed heads of flowers at the
ends of its shoots. The shrub is the boxwood's with larger, fewer tufts.
The heads stand over the upper two thirds of the dome, a golden angle
apart. A head is not a ball. Its florets are set over a cap by Vogel's
model, and each floret is four small balls in a cross about a middle of
another colour, lying on the cap, because a real floret has four
petal-like sepals. Four cells is the least a cross can be across, so a
head has a few dozen florets where the plant's has some five hundred.
The florets of a head take two colour numbers at random, which the sets
paint as two tones of blue, pink or white, or as blue running to pink.

<img src="images/plant-hedge.png" width="330" alt="A clipped box hedge in bricks, five times as long as it is thick, with red berries over its top and sides"> <img src="images/plant-hydrangea.png" width="330" alt="A hydrangea in bricks: a rounded bush of leaves on a few stems, carrying domed flower heads of small blue and pink florets">

#### An arch of hedge

<img src="images/arch-hedge.png" width="330" alt="A round arch built as clipped hedge: lumpy tufts of leaves all over its band, light on top and dark underneath, standing on brown stems at its two feet"> <img src="images/arch-hedge-pointed.png" width="330" alt="A pointed arch of hedge with red berries among its leaves">

With **Texture** set to hedge, an arch is built as clipped hedge
([core/src/tree/over.rs](../core/src/tree/over.rs)). The hedge laid
along a line, above, is grown straight and then bent, which suits a line
on the ground. An arch's band climbs and comes down again, and a hedge
bent along it would be a wall laid over: its top would face sideways at
the crown and its stems would run along the soffit. The hedge is
therefore grown from the arch's own distance function $`d`$ (section 5),
which is negative inside the band.

The tufts are the hedge's own, the same balls of leaves set back from a
face by the same rule. What is new is where they go. Let
$`e(p) = d(p) - 1`$, the band made one cell larger all round. Points are
taken on a lattice $`s = 1.15\,m`$ apart, where $`m`$ is the size of a
tuft, each layer half a step along from the last. A lattice point $`p`$
with $`|e(p)| \le s/2`$ is moved onto the surface,

```math
q = p - e(p)\,n, \qquad n = \frac{\nabla e}{\lVert \nabla e \rVert}
```

with the slope $`\nabla e`$ taken by differences half a cell each way,
and a tuft is set at $`q`$ looking along $`n`$. One layer of the lattice
lies within half a step of any face, so every face has one layer of
tufts a step apart whichever way it looks: both fronts, the outside and
the soffit. A tuft of radius $`r`$ is then held $`r + 1`$ deep, or at
the middle of a band thinner than that, so that the clusters of leaves
that stand out of it stay inside. The inside is filled with balls on a
coarser lattice, each of radius 0.4 less than its depth under the
surface, so none of the filling shows.

The finished hedge $`h`$ is cut off where the enlarged band ends:

```math
f(p) = \max\bigl(h(p),\ d(p) - 1\bigr)
```

Each of the two is no more than the distance to its own solid, so their
maximum is no more than the distance to what the two share, and the
fitter's skipping of far cells stays sound. The hedge therefore stands
one cell outside the plain arch at the most, on any face, and the
opening keeps its shape. Measured on arches 60 across, 10 thick and 12
deep, the opening of a round arch is 46 wide and 25 high plain and 45 by
25 as hedge, a pointed arch's 48 by 44 and 47 by 45, and a parabolic
arch's (now the conic arch at weight 1) 36 by 25 and 37 by 25.

The band is enlarged by that cell because of what was measured without
it. Held inside the band itself, as a hedge's tufts are held inside its
box, the hedge filled three fifths of the plain arch's cells and looked a
cell thin on every face. Grown over the enlarged band it fills seven
tenths to three quarters of them, with the hollows between tufts at the
arch's own surface and the tops of the tufts a cell proud of it, cut
level there.

Where the band stands on the ground its lowest tenth, 2 to 6 cells, is
bare of leaves, and stems stand in it, as a hedge's do. Leaves are light
where the sky is over them and dark where open air is under them, by the
rule every plant's leaves have, which makes the soffit dark. A hedge is
6 cells thick at the least, so a band thinner or less deep than that is
grown 6 thick and 6 deep, as a maze's hedges are. More than a million
cubic cells of band is built at the finest larger brick size that fits,
as a hedge maze is.

Nothing in this knows that the solid is an arch. A spline and a Bézier
curve pass through the same function and would be grown the same way.
They are not offered, because only arches have been looked at. The
round arch above is 5,010 bricks.

#### The flowers

<img src="images/plant-sunflowers.png" width="330" alt="Three sunflowers in bricks, of different heights, facing the same way: dark hearts ringed with lighter seeds and yellow petals, on stout stems with broad drooping leaves"> <img src="images/plant-tulips.png" width="330" alt="A clump of tulips in bricks: orange cups flamed with red on bare stems, with strap-shaped leaves arching from the ground">

A flower is small, and a part must be two cells thick to be built, so the
flowers are large: a sunflower is 90 cells tall with a head 34 across, and
a tulip 64 tall with a cup 12 across. The head sets the size. A seed is a
ball two and a half cells through, and a head needs some dozens of them
before it reads as a disc of seeds and not a button.

A sunflower's head is built as the plant builds it, by Vogel's model
([Fermat's spiral and the golden angle](https://en.wikipedia.org/wiki/Fermat%27s_spiral#The_golden_ratio_and_the_golden_angle)).
The seed numbered $`k`$ stands at

```math
r_k = c\sqrt{k}, \qquad \theta_k = k \cdot 137.508^\circ
```

from the middle of the disc, with $`c = 1.3`$ cells. Each seed is a
golden angle on from the last, which packs them evenly at any size of
head. Rings of seeds, the obvious alternative, leave gaps between the
rings and line the seeds up in spokes. The inner seeds have one colour
number and the outer ring another, the disc bulges a little in the middle,
and its back is a coarser plate of the same pattern in green. The disc is
a cushion a third as high in the middle as it is wide across its radius,
and each petal is cupped forward where it leaves the disc and laid back at
its tip, so the head has depth and a rolled rim. A flat disc with flat
petals, which it was at first, read as a plate on a stick. Round the
disc are the ray florets, the petals: 13, 21 or 34 of them by the size of
the head, Fibonacci numbers as a real head's are, with a second row behind
and between the first. Each petal is two round ribs side by side at its
root that meet at its tip, so it is flat and pointed. The head faces to
one side and nods by an amount **Nod of the head** sets, and the heads of
a clump face the same way to within 35 degrees, as grown sunflowers all
face east ([common sunflower](https://en.wikipedia.org/wiki/Common_sunflower)).
The stem carries heart-shaped leaves, each a fan of five ribs, a golden
angle apart and smaller towards the top.

A tulip is a cup of six petals in two rings of three, the inner three
standing in the gaps of the outer, on a bare stem with two or three
strap-shaped leaves from the ground
([tulip](https://en.wikipedia.org/wiki/Tulip)). Each petal is three ribs
side by side, bowed out from the base of the cup and in again at the lip,
with the middle rib the longest so the petal comes to a point. The cup is
1.25 times as tall as it is wide. The two rings have different colour
numbers, so a cup can be one colour, two tones or flamed. A leaf is three
ribs that leave the ground nearly upright against the stem and turn
outwards along their length.

A clump of either flower is several plants from one seed. They stand
round the first by Vogel's model again, each at its own height between
60% and 96% of the tallest.

A peony is the double kind
([*Paeonia lactiflora*](https://en.wikipedia.org/wiki/Paeonia_lactiflora);
[its flower forms](https://americanpeonysociety.org/?p=35)): a few broad
guard petals outside, and inside them round after round of narrower ones.
It opens from a hard round bud, through a soft ball, to a full-blown bowl.
The petals are set by the golden angle, the innermost first, so that no
petal stands behind another in any round. The petal numbered $`k`$ of
$`N`$ has the place $`t = (k + \tfrac12)/N`$, 0 for the innermost and 1
for a guard petal. It leaves the heart leaning out from the bloom's axis
by $`\lambda`$ and curls back in by $`\kappa`$ along its length:

```math
\lambda = 0.25 + 0.5\,t + o\,(0.2 + 0.95\,t^{1.3}), \qquad \kappa = \left(1 - o\,(0.35 + 0.6\,t)\right)(1.5 + 0.9\,t)
```

in radians, where $`o`$ is **How open the bloom is**, from 0 to 1. At
$`o = 0`$ every petal stands nearly upright and curls over hard, and the
bloom is a ball. At $`o = 1`$ the guard petals lean right out and lie
nearly straight, and each round inside leans and uncurls less, which is
the bowl. One setting therefore takes the same petals from bud to full
blown. A full bloom shows a heart of stamens in a third colour. The plant
is a clump of stems from one crown, each with leaves of three lobed
leaflets and one bloom.

<img src="images/plant-peony.png" width="330" alt="Three pink peonies in bricks, full blown: bowls of many layered petals, darker towards the middle, on leafy stems"> <img src="images/plant-peony-bud.png" width="330" alt="The same peonies in bud: round balls of closed petals on the same stems">

Petunias are a low mound of small leaves covered in funnel-shaped flowers
([*Petunia x hybrida*](https://plants.ces.ncsu.edu/plants/petunia-x-hybrida/)).
The flowers stand over the mound a golden angle apart, facing outwards and
up. A flower is a short green tube, five lobes round its mouth, each
leaning back so the face is a shallow funnel, and a throat of another
colour number in the middle. **How far it trails** makes the mound smaller
and sends stems out from under it along the ground, each ending in a tuft
of leaves and a flower.

#### Reeds

<img src="images/plant-reeds.png" width="330" alt="A stand of bulrushes in bricks: thin green stems each with a brown sausage-shaped head and a pale spike above it, among long narrow leaves that flop at their tips"> <img src="images/plant-petunias.png" width="330" alt="A low mound of purple petunias in bricks, each flower five lobes round a dark throat, over green leaves">

A stand of reeds is bulrushes
([*Typha latifolia*](https://en.wikipedia.org/wiki/Typha_latifolia)), or
with **Feathery plumes** the common reed
([*Phragmites australis*](https://en.wikipedia.org/wiki/Phragmites_australis)).
The bulrush is what a stand starts as because its brown sausage with the
thin spike above it can be told at this size. A plume is a soft thing,
and in bricks a soft thing is a rough lump. The stems are scattered evenly
over an oval by Vogel's model stretched to the oval's two lengths, and
like a hedge the stand has a length along x, for a bank. Every stem leans
downwind by an amount of its own that **Sway** scales. The leaves spring
low on the stem, stand nearly upright and flop outwards at the tip: the
angle from upright grows with the cube of the way along the leaf.

#### Grass

<img src="images/plant-grass.png" width="640" alt="A lawn in bricks with a high hill and a lower one raised in it: blades a brick wide with sloped tips, in three greens, over a thin skin of brown soil that follows the ground">

Grass covers the ground within its reach of a line, and everything the
line encloses if it is closed, so it is a strip along a path or a lawn of
any outline. It is a surface. Under the blades is a skin of soil two
cells thick in a colour of its own, so that a patch set on a floor leaves
no gap and a hill is closed on top. Under a hill there is nothing.

A lawn is the Landscape form, with settings of its own
(`grass::Grass`): it was a kind of plant until 2026-11-18, and kept its
settings in fields meant for other forms. It is not fitted. A lawn is a height field with
things standing on it: the ground has one height at each place, so every
brick can be written down from that height, as a bookcase's are from its
size (section 7.12). It was first grown as the other plants are, soil,
water and every blade as parts of one solid, and fitted cell by cell.
A lawn 180 cells by 120 with 24 touches then took 15.6 million samples
of its distance function, 0.53 s on sixteen threads, and every touch of
the brush fitted all of it again. Written down it takes 4 ms
([performance.md](performance.md#a-lawn)). The code is
[core/src/grass.rs](../core/src/grass.rs).

##### The ground

The ground is shaped the way terrain is in games that have a tool for it,
by touches of a brush. A touch has a place, a range $`R`$ and an amount
$`a`$, and does one of two things. A push adds a smooth hill, or with a
negative amount takes a hollow out of the ground:

```math
h \leftarrow h + a\,\frac{1 + \cos(\pi d / R)}{2} \qquad (d < R)
```

at the distance $`d`$ from its middle. That curve is level at the middle
and level again at the edge, so hills run into each other and into the
flat without a crease. A flattening touch moves the ground towards one
height $`a`$: all the way within half its range, and by a share that
falls on the same curve from there to its edge, which leaves a level
terrace with a bank that runs back into the hill. The touches are applied
in the order they were made, as strokes are.

In the editor both kinds of push are one mode of the brush, Elevation.
Alt + click makes a touch with $`a = 0`$ where the grass was clicked, and
dragging the mouse with the button down sets $`a`$ to how far the cursor
has risen or fallen from the click: up for a hill, down for a hollow. The
height is measured from the click and not from the touch's dot, which
stands at the foot of the lawn, because the click is on top of the grass:
measured from the dot, the first small movement would have raised a hill
as tall as the blades. Push up and Push down, which came before, each had
an amount set on a slider before the click, and kept it where Elevation
keeps $`a`$, so a lawn saved with them reads the same.

A touch may have a sharp edge. It then does all it does out to a band at
the edge of its range, a fifth of the range wide and two cells at least,
and falls away over that band on the same curve. Pushing up makes a
table with steep sides, pushing down a pit with steep walls, and
flattening a terrace with a steep bank. The sharp edge exists because the
easing touch cannot make a cliff under a wide level top. Its steepest
slope, half way out, is

```math
\frac{\pi\,a}{2R}
```

which reaches 45 degrees only when the amount is two thirds of the range.
Over the band the same height falls five times as steeply. A sharp touch
is kept as 32 added to the middle number of its added point, where a
flattening touch has 16, so a lawn saved before reads as it was.

A touch may also be a stroke: with Ctrl held while the button is down,
the same touch is made again wherever the cursor has moved 0.4 of the
brush's range along the ground. A patch takes 480 touches. A touch is one
of the form's added points, which grass alone has, so it is undone, saved
and copied with the form. A brush dragged across the ground was considered and not built:
the ground it leaves would have to be kept as a grid of heights in the
form, where everything a form keeps now is a few numbers a person can
read.

The height $`h`$ is worked out once for the middle of every cell the lawn
covers, and kept in a table with what else is at that cell (`Ground`).
The top of the soil is the whole number

```math
t = \operatorname{round}(h + 1.6)
```

of cells over the floor the lawn lies on, so level ground has soil in the
two cells under $`t = 2`$. The 1.6 is how far the soil stood over the
ground when it was fitted, and keeps a lawn saved then at the height it
had. The soil under a cell fills the cells from $`t - 2`$ up to $`t`$,
and further down where the ground beside it is lower, to one cell under
the lowest $`t`$ of the four cells beside it. A slope's skin then has no
gap in it. Soil columns of the same height that stand side by side are
joined into the largest boxes (`pattern::joined`), so level ground is one
brick for each tile of 32 cells by 32.

Where bare ground steps up one cell to one side and not on the side
opposite, a sloped brick fills the step, so sand going down to water is a
bank. A corner where two slopes meet is left a step.

The table answers what the land is like without the bricks being built:
`Ground::at` gives a cell's height, the top of its soil, the water
standing there, whether that water is a stream's, whether the cell is a
cliff and the height water falls onto it from, and `Ground::slope` gives
the rise each way from the heights of the cells beside it. Making the
table takes about a third of a lawn's build from nothing.

##### The edge

A lawn's ground once kept its height right up to its outline. Raised
ground then ended in the skin of soil two cells thick, standing in the
air over the floor, and a landscape looked as if it hovered. The user
asked on 2026-11-18 whether its edges could be pinned to the ground with
a slope. With **Slope down to the ground at the edges** ticked, which a
new lawn is, the ground is held under a bank that rises from the outline
at the slope $`k`$ set by **Edge slope** (0.25 to 1, and 0.5 to begin
with):

```math
h' = \operatorname{sign}(h)\,\max\bigl(0,\ \operatorname{smin}(|h|,\ k\,d)\bigr),
\qquad
\operatorname{smin}(a, b) = \min(a, b) - \frac{\max(c - |a - b|,\ 0)^2}{4c}
```

Here $`h`$ is the height the touches make, $`d`$ is how far the cell's
middle is inside the outline, and $`c = 2`$. The ground is brought down
to $`k\,d`$ where it is higher than that, so the bank reaches in as far
as the ground is high, $`h / k`$, and a higher landscape has a wider
bank. Ground dug below the floor is held the same way from underneath,
so a hollow cut by the outline rises to the floor there. Where $`|h|`$
is at least $`c`$ below $`k\,d`$ the ground is left as the touches made
it, to the bit, so a lawn with nothing raised or dug near its outline is
the lawn it was. Unticked, every lawn is the bricks it was before the
bank existed, which the test
`the_lawns_are_the_bricks_they_were_with_cliffs_at_none_and_no_raised_ponds`
holds five lawns to.

The lower of the two heights is taken by the quadratic smooth minimum
([Quilez](https://iquilezles.org/articles/smin/)), which bends from one
to the other over $`c`$ of height, four cells across at one in two. So
the bank runs into the ground above it with no crease: along a row
through a slab raised 16, the slope changes by about 0.06 from one
cell to the next, where the plain minimum changes it by the whole 0.5 at
one cell. The smooth minimum's slope is a weighted mean of the two
slopes it is between, so on level ground the bank is no steeper than
$`k`$. Clamping at 0 keeps the smooth minimum, which dips below the lower
of the two by up to $`c/4`$ where they meet, from going under the floor
at the outline.

Easing the height by a factor, $`h \cdot \operatorname{smoothstep}(d / w)`$
with a width $`w`$ from the height there, was the other way. The bank's
slope would then depend on how fast the ground rises inwards as well,
and where it rises steeply, at a table near the outline, the product
dips. That dip is a hollow at the table's foot, which the flood would
fill with a pond. Taking the lower of two heights makes no hollow the
ground did not have, because the distance from the outline has no low
point inside it.

The distance is worked out from the lawn's line, as whether a cell is
covered is. Inside a closed outline it is the reach plus the distance to
the line, and elsewhere the reach less that distance, which is 0 where
the lawn stops covering. Both are at most the true distance to the edge,
since a way out from inside crosses the line and then goes the reach
further, and both change by at most a cell for a cell. The bank is
therefore no steeper than $`k`$ anywhere, and where an outline turns in
on itself it is a little gentler than it need be. The distances take as
long as the cells' coverage, so they are worked out once for an outline
and kept with the ground (`Made::far`): a touch changes heights and not
where the outline is. Changing the tick or the slope builds the lawn
again from nothing.

Everything that reads the ground reads the held height: the soil, the
cliffs, the flood that finds raised ponds and the streams' banks. The
touches' own heights are kept beside it, since the next touch is
applied to them. What follows from that:

- **Soil.** The column under a cell goes down to one under the lowest
  top beside it, so at the outline it reaches the floor, and the
  sloped bricks that fill a step of one cell make the bank a ramp.
- **Water.** A lawn's ponds stand $`w`$ below the floor, so water stands
  only where the held ground is more than $`w + 1`$ down, which is
  $`(w + 1) / k`$ or more from the outline: 8 cells at one in two with
  the usual 3. The flood is of the held ground, so a raised hollow near
  the outline spills over the bank and holds no more than its rim
  allows, and the rule that a raised pond's banks never go down the far
  side of its rim keeps its water off the bank. The test
  `no_water_stands_on_the_bank_at_a_landscapes_edge` checks a pond dug
  against the outline and eight landscapes from Randomize.
- **Cliffs.** A bank is steep ground like any other, and is a cliff by
  the same thresholds. At one in two it is under three quarters of the
  first threshold at **Cliffs** 2 even where the steepness is made 1.15
  times more, so it keeps all its grass; at **Cliffs** 3 it thins a
  little. At one in one it is bare soil at **Cliffs** 3 and in patches
  at 2. Nothing else keeps cliffs off a bank.
- **Plants.** Randomize plants nowhere steeper than 0.45, so at one in
  two it keeps off the steep part of a bank and plants its foot and its
  knee; on a gentler bank it plants on it as on any slope. Blades stand
  on the soil of their own cell, so they follow the bank, and grow on it
  about as thickly as on level ground.

##### The foot of the edge

In the game a build rests on its lowest brick, which on a landscape with
a pond was the pond's bed, below the level the edge slopes down to. The
edge then hung above the ground by the pond's depth (the user,
2026-11-19). So the edge comes down to the deepest ground: $`D`$, the
depth under the lawn's level of the lowest the touches make any covered
cell, in whole cells (`grass::deepest`), no more than **Max depth**. With
the slope, the ground everywhere is held under the bank
$`k\,d + c`$ ($`d`$ the distance inside the outline, negative outside,
$`c`$ the knee), by the smooth minimum, and over $`-D`$ (`grass::banked`):
the bank meets level ground at the outline and goes on down past it to
the foot $`(D + c)/k`$ outside, and the landscape covers that far. The
ground grown so is the landscape's like the rest: the touches make it,
and the bank only holds it down, so a touch there digs it and the foot
goes deeper and further out ($`D`$ is worked out again over the grown
cells until it holds). The user found the first way, a skirt laid by a
rule of its own outside the lawn, "not interactable": a click there made
a touch that changed nothing. The bank goes through the lawn's level at
the outline whatever $`D`$ is, so ground inside the outline does not move
when the landscape grows. The editor draws each dot where the edge is
as built, along the outline's outward direction at that point: the last
covered cell, stepping in half a cell at a time from the slope's foot
and the most the edge wobbles past it (`state::edge_from`, once a build),
and at the ground's height there. That is out by the growth and down at
the slope's foot, and in where Curviness rounds a corner. A
drag moves the point by as much as its dot (`State::grown_out`); kept at
the grown edge, the points would move the outline, and the bank and the
ground with it, whenever a touch dug deeper. Water stands only where it
is held in: the lawn's own water in a hollow open to the edge, over the
slope or through ground dug at the outline, drains (a flood fill from
the edge through the cells of that water), and the slope outside the
outline has no water, sand or reeds. The flood that finds the ponds'
levels and the streams covers the area inside the outline alone: with
the grown slope in it, a raised pond near the outline spilled over the
bank, and its stream ran off the landscape and not to the pond below.
Dug deeper than **Max depth**, the ground stops at it; the touches' own
depth is kept beside it (`Ground::dug`), and the editor says under the
slider, and MCP in `depth_held_because`, how deep the brush digs and
where the ground stopped, since a dig that stopped without a word reads
as a brush that does nothing. The ground's table grows with the landscape, in steps of 16 cells,
and is made again on a larger one when a touch takes it past its edge.
Without the slope, the soil of every cell at the outline is a wall down
to $`-D`$. Nothing anywhere goes
under that foot: a column reaching down to a lower neighbour, a rock's
bed and a stream's bed are all held at it. The test
`the_lowest_brick_of_a_landscape_is_the_foot_of_its_edge` checks that the
lowest brick is the foot and that every cell at the outline reaches it,
on the lawns of the tests and five from Randomize, with the slope and
without.

The bank goes outside the outline and not inside, and the lawn is not
lifted. Each of the three stands the lawn $`D`$ over the ground with a
bank about $`D/k`$ wide. Inside, the bank takes the lawn: a pond dug 12 deep at
one in two took 24 cells off every side, ate into ponds near the
outline and took the table from under Randomize's fall on most seeds.
Lifting the lawn moves its surface, the plants on it and the forms
beside it up by the depth of whatever was dug last. Outside, the lawn is
the lawn it was, cell for cell, and the slope round it grows. Digging
deeper than the deepest so far changes the slope all round, so that
touch lays the whole lawn again where another lays the tiles it reaches.

**The outline.** A landscape is the area inside its dots: a cell is
covered where its middle is inside the outline (or on the slope grown
round it). **Curviness** $`v`$ blends the straight outline through the
dots towards the uniform cubic B-spline they pull towards, by
$`\min(v/30, 1)`$ of the way, as a blend of the two signed distances, so
the corners round off by degrees; past 30 the distance wobbles by
$`6\,(v - 30)/70`$ cells times value noise on squares 17 across, by the
seed. The B-spline and not the Catmull-Rom curve the spline form uses,
which passes through every dot and bulges out between them: it keeps
each corner. A save from before 2026-11-19, a strip along a line or an
outline with a reach past it, opens with dots round the cells it covered:
its edge followed cell side by cell side and made straight where it
strays by under a cell and a half (`grass::legacy_outline`). At three
quarters of a cell the steps along a gentle curve stayed, and a strip
100 by 40 opened with 46 dots; at a cell and a half it has 12, and 2 to
3 in a hundred of the cells at its edge change.

##### A floating island

With **Floating island** ticked, the lawn has no slope at its edge and no
foot: under its soil is rock down to an underside (`grass::underside`),
how deep under the lawn's level at each cell being the deepest of a bowl,
$`0.45\,D\,t^{0.7}`$ for $`t`$ the cell's distance inside the outline as a
share of the greatest, and of several half-ellipsoids,
$`d\sqrt{1 - r^2}`$: one to three narrow tips as deep as $`D`$ or nearly,
half way in or more, and four to twelve lumps a quarter to a half of the
width across and a third to two thirds of $`D`$ deep, two in five of them
drawn out into ridges two or three times as long. $`D`$ is **Protrusion**
times the island's narrower width. Where two overlap the deeper shows, so
they interlock; noise on squares 5 and 11 across makes the faces craggy;
and there are two cells of rock at least under the outline. All of it is
from the seed and the outline, worked out once for an outline and kept.
Each cell's rock goes down to that depth and at least four cells under
its soil's top, in steps of two cells, and is laid as a band of soil and
then rock in level beds three cells thick, each bed's grey by its height
and the square of 16 cells it is in. Beds at the same heights join across
cells into slabs (`pattern::joined`), so the rock is some tens of cells
to a brick.

##### Rough ground

A brush's hill is a raised cosine, so its flank rises evenly and each
cell of height is a step of nearly the same width all the way down: the
"ugly 1x1x1 microbrick diagonal staircase" the user did not want
(2026-11-19). **Roughness** $`r`$ (0 to 1) changes the touches' height
$`h`$ at a place $`p`$ before anything else reads it
(`grass::roughened`):

```math
h' = h + r\,m(h)\,\bigl(T(h, p) - h + a(h)\,\ell(p)\bigr)
```

$`T`$ is a terrace: the height is cut into steps $`s(p)`$ tall, 1.5 to 4
cells, starting at a level $`o(p)`$, and each step is level for a share
$`w(p)`$ of it (0.2 to 0.75) and rises over the rest on a smoothstep. The
three change slowly over the ground (value noise on squares 23, 13 and 37
cells across), so the terraces' edges wander round the hill and their
steps and treads differ. $`\ell`$ is lumps and dips, noise on squares 9
and 4 across, and $`a(h) = \min(0.4 + 0.08|h|, 1.5)`$ makes them larger on
higher ground. $`m(h)`$ is 0 within half a cell of the lawn's level and 1
from three cells up or down, eased between, so level ground is untouched
and the shore of a pond stays where the water was found.

A terrace is a function of the height, so ground that rose still rises:
only the lumps make a hollow, and at a cell and a half at most they are
far short of the four cells under its rim a raised pond needs. Octaves of
noise over the whole lawn were the other way, and were not taken: they
roughen ground the user left level, and give every hill the same grain.
Each place's number comes from its place and the seed alone, so a touch
works it out only for the cells it reaches, and kept with the touches'
heights (`Made::rough`) it costs a touch nothing more. Everything reads
the rough height (the soil, the water, the flood, the skirt's depth)
except the cliffs, which go by the smooth one: the risers of a rough hill
are steeper than its flank, and read as cliffs they made a band of bare
soil round every hill. The bank at the edge is laid over the rough
ground as over the smooth, so it is no steeper than its slope.

##### Cliffs

<img src="images/plant-cliffs.png" width="640" alt="Three hills pushed up with the same brush to three heights: the lowest is grass thinning on its flanks, the middle one bare soil in two browns with a tuft or two, the tallest grey rock in level beds with ledges">

Where the sculpted ground is steep, grass gives way to bare soil and
then to rock. The three hills above were made with one brush, 20 in
range, pushed 12, 22 and 36 high. The steepness of a cell is the rise
each way over the cells to each side
([finite differences](https://en.wikipedia.org/wiki/Finite_difference#Basic_types)):

```math
s = \tfrac{1}{2}\sqrt{(h_{x+1} - h_{x-1})^2 + (h_{y+1} - h_{y-1})^2}
```

The heights are the ground's as it was sculpted and held under the bank
at the edge, before any stream is cut into it, so a stream's own banks
are no cliff. The steepness is
multiplied by a number between 0.85 and 1.15 that changes slowly over
the ground
([value noise](https://en.wikipedia.org/wiki/Value_noise) on squares of
seven cells, from the seed), so the edge of a cliff wanders where
steepness alone would draw it as a ring at one height round a hill. The
**Cliffs** setting chooses two thresholds:

| Cliffs | Bare soil from | Rock from |
|---|---|---|
| 0 | never | never |
| 1 | 1.28 (52 degrees) | 2.48 (68 degrees) |
| 2 | 1.0 (45 degrees) | 1.8 (61 degrees) |
| 3 | 0.73 (36 degrees) | 1.33 (53 degrees) |

Below three quarters of the first threshold the grass grows as anywhere.
From there to the threshold a tuft is kept with a chance that falls to
one in fourteen, and on a cliff of soil one tuft in fourteen stands. No
blade stands on rock or leans over it, and no reed grows there. The
middle setting was first tried at 40 and 60 degrees. At 40 a hill 16
high pushed up with a brush 24 in range, which is 46 degrees at its
steepest, was bare soil nearly all over, so the first threshold became
45.

A cliff is laid in beds: level layers two cells thick, each in one tone,
that rise and dip slowly across the ground. Soil has the soil's own
colour and a darker one. Rock has one grey for half its beds, a darker
grey for three in ten and a paler for the rest. The top cell of a rock
column is a ledge, a part with its own colour: weathered green-grey in
the summer sets and snow in **Winter**. A rock column's top is brought
down to the next of a set of levels four cells apart, so a face is
risers a few cells tall with treads between them, and the beds show in
the risers. A face left with one cell's step for each cell was a grey
slope with no riser tall enough to show a bed. A rock column goes down
to the foot of the bed its foot is in, so every piece of it is a whole
bed and joins the same piece in the columns beside it. That took a face
from 2.5 cells of rock a brick to 3.4.

With **Cliffs** at 0 a lawn is the bricks it was before there were
cliffs, which the test
`the_lawns_are_the_bricks_they_were_with_cliffs_at_none_and_no_raised_ponds`
holds five lawns to.

##### Ponds

A push down may go below the level the lawn lies on, and a hollow dug
deeper than the water stands is a pond. With the water $`w`$ below the
lawn and the ground at the height $`h`$:

| Ground | What is there |
|---|---|
| $`h > -w + 2`$ | grass as anywhere |
| $`-w + 0.3 < h \le -w + 2`$ | grass thinning: a tuft is kept with the chance $`(h + w - 0.3) / 1.7`$ |
| $`h \le -w + 1.2`$, and not the bed | the soil is sand |
| $`h \le -w - 1.5`$, under water | the bed of the pond, with a stone on about one cell in a hundred |
| $`h < -w - 1`$ and $`t < -w`$ | water from the top of the soil up to $`-w`$ |

The water is the cells between the top of the soil and the level. It is
joined into boxes greedily from the surface down: at each cell of water
not yet in a box, a row along x widened along y or a row along y widened
along x, whichever is larger, then made as deep as it can be. A pond is a
bowl, so each layer of its water is a whole disc, which is a few wide
boxes. The usual order, from the bottom up, leaves every layer above the
lowest a ring round the box that came up through it. A pond 31 across and
4 deep, 382 cells of water, is 58 bricks from the bottom up and 33 from
the surface down.

A stone is a low dome up to five cells across and two high, lying on
the bed. Reeds
stand where the ground is within 2.6 of the water's level, as thickly as
asked. Each place a reed stands has a stand of three to six blades,
built after the user's "Smaller Pond Reeds" prefab: 154 micro wedges in
a stand 23 by 24 cells and 32 tall. A blade is a strip one cell wide
that leans out from the middle of its stand. It rises in runs of cells,
each a little over half as tall as the one under it (12, 7, 4, 2, 1 for
one 26 tall), and steps a cell outwards at the top of each, so it goes
up straight and curves over. Each run is two upright micro wedges side
by side, the lower one full at its foot and the upper one full at its
head, so the strip slants smoothly from one cell to the next. The
lowest run is the darker green, and one blade in three ends in a brown
head of runs of 2, 2 and 1. A blade that would stand in another, or in
the bank, is left out. Until 2026-11-18 a reed was a bulrush with a head
three cells across, which the user found much too large beside the
blades of grass. The Plant form's Reeds keep their own size, set by the
form's Height and spread, and are not changed. Stones and reeds are placed by numbers worked out
from where they are, so digging a pond leaves the lawn round it as it
was.

In the game's file the water is the glass material at intensity 6 of 10,
with all four of its collision flags off. The writer the editor uses
knows no water brick or material. The view in the editor draws water and
ice after every solid brick, blended over what is behind them, tested
against the depth of the solid bricks and leaving none of their own. The
basin then shows through the water, and whatever stands in front of the
water still hides it. Ice is drawn more solid than water.

With **Raised ponds** ticked, a hollow on raised ground holds water of
its own (`Waters`). The ground is flooded from the edge of the patch
inwards with a priority flood
([Barnes, Lehman and Mulla 2014](https://arxiv.org/abs/1511.04463)),
which gives each place its spill height: the height water would reach
there before it ran off the patch. A hollow is a connected set of places
lying under their spill height. With the rim of a hollow at the height
$`s`$ and the water $`w`$ below the lawn, the hollow's own level is

```math
\ell = \lfloor s - w \rfloor
```

and a hollow with $`s > 1.5`$ that is deeper than $`w + 1`$ is a raised
pond, standing at its own $`\ell`$. Each pond is as far below its own
rim as the lawn's ponds are below the lawn, so none overflows. The
lowest level is $`-w`$ as before, and a patch with no raised hollow
builds the same bricks ticked as unticked. Every raised pond once stood
at the lowest $`\ell`$ among them, which kept the levels to two and left
a hollow on a much higher hill dry. The flood is on a grid of places 2.4
cells apart, the grid the soil was laid on when it was fitted. A flood
of every cell would be six times the work for levels that are whole
numbers either way.

<img src="images/plant-stream.png" width="640" alt="A lawn with a pond in a hollow on a low hill and a larger pond below it, joined by a stream three cells wide that steps down the slope in a sandy channel">

A stream leaves each raised pond for the nearest water that stands
lower, the lawn's own or another raised pond's. Its way is the cheapest
over the grid of the ground by Dijkstra's search, where a step of length
$`d`$ onto ground at height $`h`$ costs

```math
d\,\bigl(1 + 3\max(0,\; h - \ell)\bigr)
```

so it goes round a rise sooner than through it. A way that climbs more
than 1 over the pond's own rim is refused, and that pond has no stream.
The way is smoothed, then swung to each side by up to 2.4 on a sine 28
long whose phase comes from the seed, with no swing at either end.

The water's level is worked out a cell at a time along the stream. It
starts at the pond's level, never rises, and stops at the level $`r`$ of
the water it reaches. With $`b_k`$ the lowest sculpted ground within 1.8
to either side of place $`k`$, on gentle ground it is

```math
z_k = \max\bigl(r,\; \min(z_{k-1},\; \lfloor \min(b_k, b_{k+1}, b_{k+2}) - 0.5 \rfloor)\bigr)
```

which keeps it under both banks, in a channel. The two places ahead
count only while the ground stays gentle. Where the ground drops by 0.8
or more for each cell along the stream, the level is

```math
z_k = \max\bigl(r,\; \min(z_{k-1},\; \operatorname{round}(b_k + 1.6))\bigr)
```

which is the top of the soil beside it: the water lies on the face and
is seen from the side. In a channel it would run down a trench several
cells deep, out of sight. The channel is cut 2.8 under the water over a
width of two cells, with banks that rise over the next cell and a half
or more, and water lies within 1.7 of the stream's middle: three cells
across. It was six, which the soil needed when it was balls on the 2.4
grid and a narrower channel closed over. **River width** multiplies the
1.7, and the bed's flat middle and the reach of the stream's sand widen
by as much (the user asked for wider streams, 2026-11-19); a new lawn
starts at 150%, a stream five cells across.

<img src="images/plant-waterfall.png" width="420" alt="A pond on a table of raised ground, a notch in the table's edge, a sheet of water down a grey rock face in level beds, and a pond at its foot"> <img src="images/plant-waterfall-side.png" width="420" alt="The same fall from the side: the water stands against the rock face from the lip to the foot">

The water at each place reaches up to the level of the place before, so
a stream is one piece of water from the pond it leaves to the water it
reaches. On gentle ground that fills the corner of each step. Where the
ground is a cliff the levels drop several cells from one place to the
next, and the water between them is a sheet standing against the face:
the waterfall. Nothing else makes one, so a stream that meets a cliff
part way down falls there and is a stream again below. A drop of two
cells or more is a fall. The ground within six and a half cells of one
is rock, since sand does not lie on a face, and no grass or reed stands
there. Where a run of drops that has a fall in it comes down three cells
or more in all, the place it ends is the foot: the water within 3.6
cells of it has white water for its top cell, with a chance that falls
from 1 at the foot by a quarter for each cell away.

A stream's bed is sand, it has a third as many reeds as a pond's margin,
and a stone in it is a single cell, since a pond's stone would dam it.
In the game's file the stream, the fall and the white water are the
pond's water, and ice with it when frozen. Twelve streams are made at
most, and a patch over 400,000 places of ground has no raised ponds.

##### A pond open to the edge

The lawn's own water in a hollow open to the landscape's edge would run
off, and until 2026-11-20 none stood there: the hollow was dry, ringed by
the sand of the level its water would have had. The user chose instead
that such a pond stands at the lowest point of its rim, and falls over
the rim there (`grass::spill`).

After the cliffs are laid, the covered cells are flooded from the edge of
what is covered inwards (a priority flood, as for raised ponds), which
gives each cell its spill height $`s`$: the lowest a path out of it must
climb to. The cells whose water would drain and lie under their spill
height, side by side, are a basin, and every cell of one basin spills at
one height. Water stands in a basin's cells that lie a cell or more under
it, at $`\lfloor s \rfloor`$. The sand round the lawn's own level, which
no water reaches now, is soil again, and sand is laid round the new
level, from it to 1.2 over it and at most four cells from the water.

The lip is the cell beside the basin whose own height is $`s`$ and
which has a way out: a neighbour off the covered ground, or one whose
spill height is lower. From it the fall goes down the steepest way, to
the lowest neighbour lower than it whose spill height is under $`s`$, until
none is lower: on a sloped edge, the landscape's foot. Each cell of the
fall, with a cell to each side across its way, has water one cell deep
that reaches up to the level of the cell before, as a stream's fall
does, on rock; it lands in white water, and a pool of radius 2 round the
landing that is no higher than it. Where the lip is on the outline of a
lawn whose edge is a wall, the fall stands in the cell outside it, from a
cell over the foot up to $`\lfloor s \rfloor`$, white at the bottom; off a
floating island it hangs eight cells into the air and ends in spray.

The tables are kept from one build to the next, and a build works out
only the cells a touch reaches; so the cells the pass changes are noted
with what they were, and put back before the next build, which runs the
pass afresh on the whole table.

##### How deep the water stands

**River depth** $`R`$ and **Pond depth** $`P`$ set the beds of the water
once it stands where it does, after the spill (`water::deepened`): the
surface, and so the shore, does not move. Each cell of water that stands
level (not a fall's) has $`d`$, its distance from the shore, a two-pass
chamfer distance (Borgefors 1986, steps of 1 and 1.4), 1 beside dry
ground. Its depth is

```math
\min\left(D,\; 1 + (d - 1)\,\frac{D - 1}{b - 1}\right)
```

rounded, with $`D, b`$ being $`R, 3`$ for a river's water and $`P, 6`$
for a pond's: a cell deep at the shore and the depth three or six cells
in. A stream's water (from a raised pond) is a river's; of the rest,
water too narrow to hold a disc $`7r + 4`$ across ($`r`$ the River width,
1 at 100%) is a river's and the rest a pond's: the water's
[opening](https://en.wikipedia.org/wiki/Opening_(morphology)) by that
disc, the cells within its radius of a cell at least that far from the
shore. 0 for either leaves that water as dug. A bed is no deeper than
the cell over the landscape's foot nor than **Max depth**, and the foot
comes down to the deepest a bed may be set to: ground dug under the
lawn's water counts $`\max(R, P)`$ under the water and the soil's 1.6
over its bed (`deepest`). Each depth is held to **Max depth** less the
water's depth and 2 (`Grass::clamped`). What a build set is put back
before the next is made from it, and the cells whose bed is other than
the last build's are laid again, which may be past a touch's reach.

A raised pond's cell beside dry soil lower than its water is made its
rim (`water::rimmed`): the flood's grid is 2.4 cells, and by a cliff
within a step of a pond's edge a cell was given the pond's water with
nothing holding it. A ledge of rock comes no lower than the cell over
the foot.

##### A landscape from a seed

<img src="images/plant-landscape.png" width="640" alt="A lawn 180 by 120 made a landscape: a table of rock with a pond on it and a waterfall down its side, a river, birches, a cherry in blossom, a willow, bushes and flowers">

**Randomize** composes a landscape for a lawn from a seed
([core/src/grass/land.rs](../core/src/grass/land.rs)). The ground it
makes is a list of touches, the touches a hand would make with the
brush, on a terrain, so it can be changed afterwards one touch at a time.

The terrain ([core/src/grass/terrain.rs](../core/src/grass/terrain.rs))
is the first touch. It says where the landscape's middle was, how broad
the terrain is (the square root of the area of the dots' box), how high
it stands and its seed, and the heights are worked out from those
whenever the ground is made, so no grid of heights is kept in the form.
A touch and not a setting, it moves with the lawn, grows with **Area
Size** (which scales a touch's range, its breadth) and is undone as a
touch is. Until 2026-11-23 the ground was the touches alone: a tilt, a
ridge of two or three hills and a few mounds, each a raised cosine on
level ground. On a landscape 1000 by 800 those were bumps a tenth of the
size wanted on ground that was mostly flat (the user).

At a place $`q`$, measured from the middle in breadths $`b`$:

- gradient noise in five octaves, each twice as fine, half as strong and
  turned by about 37 degrees (fractional Brownian motion), the largest
  features about $`b/2`$ across;
- the place moved first by two more such noises a third as strong
  (domain warping), so that ridges bend, valleys wind and nothing lines
  up with the noise's lattice;
- ridged noise (one less the size of gradient noise, squared, each octave
  weighted by the one before) mixed in by a slow noise over about two
  fifths of the landscape, for crests and the valleys between them;
- the result ranked over the places inside the outline: the lowest
  eighth is lowland, sloping gently from the lawn's level up to 6% of the
  terrain's height where the hills begin, and the highest stands at the
  terrain's height, so every seed has the relief asked for;
- every hollow half filled and drained by a valley cut through its rim
  (Lindsay's hybrid of breaching and filling, 2016), so that it holds no
  water: a hollow in it would be a raised pond, and noise has hundreds.
  The flood from the outline inwards (priority flood) gives each place
  the level it would be filled to and its way out; the hollows are raised
  by half of how far they are under their rim, and from each lowest place
  the way out is cut down so that it falls all along, its sides brought
  down half as far. Filled to the rim, as until 2026-11-24, every hollow
  was a level floor, and a broad one the size of a hill.

The terrain's height is **Terrain height** (100% at the start) times
$`0.32\,b^{0.85}`$: 26 on the lawn a landscape starts at (216 by 144),
57 at 500 by 400 and 103 at 1000 by 800. Slower than the breadth, so a
large landscape's relief is gentler for its size and the bank at its
edge leaves its hills most of their height. Under the lawn a landscape
starts at ($`b`$ 176) it is gentler in proportion to the lawn, 26 times
$`(b/176)^{1.5}`$: about 20 at 180 by 120 and 6 on a lawn 80 by 60, whose
bank and ponds had no room under hills a sixth of its breadth high. It is worked out on a grid a cell apart up
to a breadth of 200 and a two-hundredth of the breadth apart past that,
and read between the grid's places by Catmull-Rom splines. Noise at
every cell of a landscape 1000 by 800 was 0.3 s of processor time for
each ground made; on the grid it is 60,000 places. Everything in it is
whole-number hashing and the four operations of arithmetic, so it is the
same on any machine.

Sizes go by $`u`$, the square root of the patch's area. The touches on
the terrain, in order:

| What | How |
|---|---|
| The terrain | as above |
| Valleys | the terrain brought down to the lawn's level, flattening in full to half their range and easing back over the other half: under the fall's lower pond and each mere, twice the larger of 0.65 of the pond's range and 3 more, and 1.6 times the terrain's height about it (so level just past the water, and no steeper than about one in one easing back); along the river's way, twice the larger of 1.1 river ranges and 2 more, and 1.25 times the terrain's height, at most $`u/5`$; a tarn's shelf, brought to the terrain's height where it is. The larger of the two and not their sum, as until 2026-11-24: then the level ground round each pond reached as far past it as the hills were high, and on a landscape 1000 by 800 the ponds and their plains were most of it |
| The fall | a table with a sharp edge, $`0.2u`$ in range (11 to 40) and 0.7 of that high, on the terrain brought level under it to its height at the table's middle (a sharp flattening of the table's own range before it), so that its top is level and the upper pond's rim as high all round, and no taller than the bank at a sloped edge lets it stand over that terrain; a hollow on it by its rim; a pond's hollow (below) $`0.17u`$ in range under that rim |
| Ponds | one for every 9,000 cells and one more, from 2 to 6: after the fall's two, by turns a tarn, a hollow on a shelf high in the hills, and a mere, a hollow in the lowest place tried. A tarn goes on the place tried that is highest and fairly level, less the terrain's height for every $`0.6u`$ it is from the nearest lower water (the river, the fall's lower pond, the meres so far), and only where the straight way down to that water is under the tarn's level, misses the table and is under $`u/3`$ long; with no such place, a mere. Every pond but the table's is a pond's hollow: a bell over the distance to a closed spline (the Spline form's centripetal Catmull-Rom) through sixteen points, one each sixteenth of a turn round its middle, each from 0.95 of its range in to 0.43 of it by three octaves of gradient noise read round a circle, so that its shore has bays and spits. Randomize keeps the sixteen points after the pond's touch (`POND_POINT`), and dragging one moves the shore out or in along its way. **Pond size** $`q`$ (1 at 100%) widens the fall's lower pond and the meres by $`q`$, and a tarn's hollow by $`q`$ up to 1.6. On a landscape larger across than the one a landscape starts at, $`q`$ grows by the square root of how many times larger (the river's width by the whole of it), so that water is a feature of a large landscape and not most of it |
| A river | kept as its control points (`RIVER`): a level bed laid last by touches that flatten with a sharp edge, half their reach apart along the spline through the points, each point saying the river's reach there ($`1 + 3.5r`$ wide, wider and narrower by up to a third by noise; no wider than the room about its head) and its bed's height. From inside the lower pond, the two one water, a bed 3.5 under the water; and from half a reach inside the outline, on down a sloped edge's bank until it is under the water, a sill a cell higher, the lip its water drains over (see *A pond open to the edge*). Where the pool is so near the edge that this leaves no bed (all sill past the head, or one touch of bed), the sill was the river's whole length, at its water's level and so dry, a trench beside the pool: there the bed runs on down a sloped edge's bank while the bank holds its water in, the sill is only its last reach, and one more touch of bed reaches well inside the pool so that the two are one water. A mere near the river or the pool is joined to it by a channel kept the same way |

The river's way is the cheapest over the terrain from the lower pond's
rim to off the patch within sixty degrees of downhill from the fall
(Dijkstra's, on a grid $`u/150`$ apart and 2 cells at the least), a step
costing its length and that again for each twelfth of the terrain's
height the ground there stands, with a little noise so that on level
ground it winds; kept off the table and out of the pond. So it keeps to
the lowlands and the valleys between the hills, and crosses a saddle only
where there is no way round. It then meanders: the way is taken at a
point every eighth of a meander (three reaches at most), each pushed
across it by a sine-generated curve (Langbein and Leopold, 1966), and the
Spline form's curve laid through them. The curve's heading off the
valley is $`w \sin(2\pi s / M)`$ along its length $`s`$, so it crosses
the valley steeply and rounds each bend over most of its length; it is
$`J_0(w)`$ of its length down the valley. A meander is 12 river widths
(24 reaches) long down the valley, as alluvial rivers' are, but no longer
than a third of the river, and no shorter than lets its bends swing their
full way; $`w`$ is up to 1.25 radians, held to where no bend's radius is
under 0.6 of the river's reach or two studs (10 microbricks, the plates'
grain), goes from three fifths of that to all of it along the river by a
slower noise, and each bend is up to a fifth longer or shorter. The
curve's drift to one side is taken off over each meander, and it does not
swing within three reaches of either end. The fall is set where its pool stands lowest on the
terrain, of eight places across at each of four up the room to spare
(given first to the river, up to ten river reaches and two fifths of what
is spare, so that it has room to meander), and the table no lower; each
pond at the place, of two dozen tried, that is clear of everything there
and best for it. Uphill
is the way the editor's view looks when Randomize is first pressed,
rounded to 5 degrees, so the table is beyond the fall and its cliff faces
the camera (the user's request, docs/plan/plants.md §5.3.1). The lawn
keeps that facing, and every later press composes for it. Over MCP it can
be given; with none, which way is uphill comes from the seed.

The ground is then made, which takes a millisecond or two, and looked
at. If no stream on it comes down six cells or more, the fall is
composed again, up to ten times: with a higher table, then turned to
face another way, then smaller. Facing a view, the tries turn by 0, +25,
-25, +50, -50, +80 and -80 degrees from it and then round the patch, by
180, +130 and -130, so a patch with room one way only still gets its
fall; with no view, by 2.4 radians a try. Each try uses the seed and the number of
the try, so one seed always ends at one landscape. A patch under about
28 cells across has no room, and is told so.

Where the edge slopes, the bank would bring the table down near the
outline and take the upper pond's rim with it. Without allowing for it,
no try at a patch 80 by 60 had a fall, and most at 180 by 120 had none.
So the upper pond is kept a bank's width in from the outline: its range
plus $`(t + c) / k`$, with $`t`$ the table's height and $`c`$ the bend of
the bank. The fall is set no further uphill than
leaves that room, and to the side where there is room. Where there is
none, the table is made lower to fit, though never under $`w + 6`$. At one
in two a patch needs an outline 36 across for a fall, against 20 with
the edge unticked.

Plants are set on the finished ground (`land::planting`). Nothing stands
in water, on a cliff, on ground steeper than 0.45, within three cells of
the edge or within ten of falling water, and nothing reaches over water
at its foot (`land::foot_reach`): a tree's trunk, at the widest its age
may make it (a kapok's buttresses three times as far), and any other
plant's spread is clear of every cell of water. Only the foot's own cell
was asked to be dry, and a flower or a bush a cell from a river's edge
spread over the water, and a large willow's trunk stood in it (the user,
2026-11-22: "flowers and trees keep spawning over the rivers"). Each **Climate** grows its own
kinds and no others (the user, 2026-11-19):

| Climate | Trees (low ground; high ground; by water) | Bushes | Flowers | Fungi |
|---|---|---|---|---|
| Temperate | birch, cherry, oak, beech; pine, Scots pine, birch; willow | boxwood, hydrangea | tulip, daffodil, daisy, peony, sunflower, petunia, bed | fly agaric, porcini, chanterelle, bracket |
| Mediterranean | cypress, date palm; cypress; date palm | agave, yucca, prickly pear, boxwood | sunflower, daisy, petunia | none |
| Desert | saguaro, Joshua tree (a yucca on a trunk), candelabra; saguaro, Joshua tree; Joshua tree | organ pipe, prickly pear, agave, yucca | barrel, aloe | none |
| Tropical | coconut palm, date palm; coconut palm; coconut palm | hydrangea, aloe | petunia, sunflower | none |

The Hedge plant is left out, since it is to become a texture, and so are
the potted plants, the vine and the single flower head, which belong to
a garden. "By water" is within seven cells of water and no more than three
above it; "high ground" is over half the lawn's greatest height. An oak
grows only where the tree is 60 tall or more and a beech from 85, because
an oak or a beech smaller than that is a trunk with a few tufts of leaf.
One drawn smaller is, three times in five, an older tree at that least
height, and a birch the other two. When a small one was always a birch, a
temperate landscape 180 by 120 grew 14 birches and a cherry on one seed.
Two trees stand at least 0.8 of their two spreads apart, so crowns
overlap by a fifth at most.

Each tree has an age, and its height, its width, its trunk and its
extras go by it (`land::Age`). A wood is of all ages, and a grove spreads
out from the trees that began it, so a tree set beside another is a
generation younger than it on the whole. The first tree of a grove is a
sapling 15 times in 100, young 25, mature 45 and a veteran 15; each
generation out moves the throw 0.12 towards the young, up to three, where
half are saplings and none is a veteran. So the youngest stand at a
grove's edges, as they do where a wood is spreading.

| Age | Height, of $`u`$ | Trunk width | Width for its height |
|---|---|---|---|
| Sapling | 0.17 to 0.25 | 75 to 92% | 0.07 narrower |
| Young | 0.25 to 0.34 | 88 to 105% | 0.03 narrower |
| Mature | 0.34 to 0.46 | 98 to 118% | as drawn |
| Veteran | 0.46 to 0.56 | 118 to 150% | 0.08 wider |

A veteran is about three times a sapling's height, as an old oak of 25 m
is to one of 8. Its trunk is thick for its height, since a tree's girth
goes on growing after its height has stopped. A tree's width for its
height is drawn from 0.82 to 1.2 of its kind's proportions and moved by
its age: a young tree reaches up for the light, and one grown old in the
open is broad. The heights are held to each kind's (34 to 130, a Joshua
tree 30 to 60, a saguaro or candelabra to 110, a kapok 100 to 190).

Where a tree stands changes it too. Each tree within 1.3 of the two
crowns' spreads takes 6 from its fullness, up to two of them, since a
crown in another's shade is thinner. On a slope a tree is crookeder, by
25 points of bend at the steepest; a veteran by 12 more and a sapling by
10 less. A palm leans by up to 27 points on a slope and 15 more by water,
as coconut palms lean out over a shore. Every number is held to its
kind's limits (`land::limits`), which a test holds every plant of every
climate to.

Like grows by like. Seven tries in ten for a tree are beside a tree
already there, 1.7 to 2.2 of its spread off, and take its kind nine times
in ten where that kind grows there: groves. Otherwise a tree's kind is
that of the square 80 cells across it stands in, three times in four,
and any the fourth. Bushes stand in clumps of two to five and the
boxwood and hydrangea in short rows of three to six one time in two,
just outside a tree's crown; flowers in drifts of three to eight a
little further out. A clump or drift takes the kind of the nearest of
its group within 14 cells, or of its square 45 across, and one member in
four is of the kind that grows with it (tulip and daffodil, daisy and
peony, petunia and a bed, boxwood and hydrangea, sunflower and daisy;
agave and yucca, barrel and prickly pear, and so on). A clump of one is
taken up again. Fungi grow in troops of three to ten under the trees they
live with, a third to three quarters of the way out under the crown:
fly agaric under birch and pine, porcini under oak and beech,
chanterelle under beech and pine. A bracket grows on the trunk of an
oak, beech or willow 60 tall or more, four to twelve cells up, against
the trunk's side, a cell off the wood by its kind's girth.

Every plant's own numbers are drawn about its kind's: its seed, its
height and spread (its width 0.82 to 1.2 of its kind's proportions), its
fullness 22 and its bend 25 either way, its count a third of its range
either way, and a trunk 90 to 112% of the usual for a kind with one; an
oak, a beech, a willow and a kapok are 85 to 100 full, since in scale
with a lawn they are half their usual size or less. A yucca in the desert
grows on a trunk, a Joshua tree. A share of each kind has its extras:
coconuts or dates on 45 in 100 of the mature palms, a bunch on a third of
the bananas (one on each stem of the clump grown enough to fruit), flowers on a quarter to a third of the cacti and
succulents, berries on one box in eight, and a broadleaf tree bare, as a
dead or dying one stands in a wood: one veteran in twelve and one other
tree in seventy, and in autumn as many again of the deciduous ones, the
first to drop their leaves. Never a pine's star or anything else that is
no part of a wild plant. Ivy is on over half the oaks big enough for it,
two beeches in five, a third of the Scots pines, and vines on half the
kapoks, a fifth more of each on a veteran (see
[Ivy and vines](#ivy-and-vines)); how far each one's ivy has grown goes
by its age, 10 to 40 on a sapling, 15 to 55 on a young tree, 30 to 80 on
a mature one and 55 to 100 on a veteran, and how long a kapok's vines
are 30 to 85, never to the ground through the undergrowth
(`land::ivy_growth`). They are drawn before the lianas,
orchids and brackets, which keep off a tree that has them, from numbers
of their own. Bushes are a third to a half and flowers a sixth
to a quarter of a middling tree's height. **Trees**, **Bushes**,
**Flowers** and **Fungi** each set how thickly their group grows: at 100,
a tree tried for every 1,400 cells, about as many bushes, half as many
again flowers and two troops under each tree that has any; below, the
group found as at 100 and the slider's share of it kept, evenly over the
lawn (`land::thin`), so that 20 is a fifth of 100 (found as many as the
slider asked, the room ran out at the top of the range and 20 planted half
of 100). A tree's height is between **Tree height**'s Min and Max by its
age, the Max held to 0.56 of `u` on a small lawn; its trunk, a palm's lean,
ivy's growth and vines' length are between their own Min and Max
(`land::Ranges`). A lawn saved
with one **Foliage density** gives it to all four. There are never more
than 80 plants (18 trees, 20 bushes, 28 flowers and 14 fungi at most),
nor more than 260,000 bricks as reckoned from each kind's usual count,
on a lawn of 50,000 cells, and in proportion on a larger one. A banana
is a clump of one to four stems (`land::clump`): one alone 1 time in 5,
two 7 in 20, three 3 in 10 and four 3 in 20, chosen by its seed so that
nothing else is drawn differently, as a mat of *Musa* is a mother plant
with a sucker or two coming on, thinned by growers to three or four. Its
suckers widen the ground it keeps clear under it, and its bricks are
reckoned with theirs.

Where a bound holds the plants (the lawn's share of bricks, or the most
this computer gives), each group keeps as many as its share holds,
chosen evenly over the lawn (`land::thinning`): one from every square of
64 cells that has any, then a second from each, and so on, each square's
by the plants' own seeds. Where trees were cut, the landscape is planted
again with the trees kept, and a try for a bush or a flower that falls
to a tree cut is a place anywhere on the lawn, so the plants that would
have stood round it are spread as that tree was. The plants used to be
kept in the order found: the trees of the groves begun first, and the
bushes and flowers round them, so a large lawn held by its bricks was
planted in patches (the user, 2026-11-22: "it didn't spread the plants
which were placed down across the entire area of the land"). On lawns
1000 by 800 and 2000 by 400 at 75% under this computer's 4 million
bricks, seeds 1 to 4, the squares of 100 cells of dry ground with no
plant fell from 9 to 19% and 26 to 33% to 6 to 12% and 10 to 16% (with
no bound, 3 to 8% and 4 to 10%).

Each plant is a form of its own in the workspace, on the lawn's grid
and joined into the lawn, its foot one cell into the soil. It carries a
mark in its `weights`, which a plant has no other use for: a fixed
number and a hash of its settings, its colours and where it stands from
the lawn. The next Randomize removes the plants whose mark still agrees
with what they are. A plant that was moved, resized or recoloured no
longer agrees, and a plant added by hand has no mark, so both are left.
A list of the plants kept by the editor was the other design. A save, a
copy and an undo would each have had to carry it, and a mark is part of
the form.

The plants are set down without bricks and built one at a time on
another thread (`State::build_owed`), so the press costs the lawn's own
build. Bricks of forms that an undo removes are set aside, and a redo
gives them back without building.

##### Blades

The blades are in tufts on a grid shaken so that no rows show, three to
five blades to a tuft, each on a cell of its own beside the tuft's
middle, each of its own height and lean and one of three greens. A blade
is a column one cell wide with a sloped brick for its tip, the top two
fifths of it, sloping the way the blade leans. Where a blade leans far
enough to pass over the next cell it goes on there, and its two lengths
share one cell's height so that they meet face to face. Blades stand on
the ground wherever it has been pushed to.

A fitted blade was a round rib nearly two cells through, and what the
fitter made of it was a column with sloped bricks about it. The column
and its tip are that written down, one cell through, so a tuft has one
more blade than it had, to cover the ground as before. The lawn of 24
touches is 27,600 bricks where it was 63,500.

Two blades may want the same cell. The tufts are always taken in one
order, the first blade to ask for a cell has it, and nothing is put over
a blade's tip. Each tuft is placed and shaped by numbers worked out from
its own place on the grid of tufts. They were drawn in turn from one run
of numbers, which gives a tuft another shape whenever a tuft before it
changes, and makes one part of a lawn depend on all of it.

##### Studded plates

The Studded plates style (`grass::style`, `grass::plated`) builds the
ground of the game's studded plates and ramps. It is laid out over the
whole ground after the ground itself, in under a millisecond, and its
tables are kept with the ground, so a tile lays its share as it lays its
soil.

**Blocks.** The ground is cut into blocks a stud (5 cells) across on the
form's own stud grid, cell multiples of 5. A block whose 25 cells are all
dry soil, clear of water, sand, reeds, streams and falls and two cells or
more over any water, is a plate block: one column of plates, its top the
mean of its cells' tops taken down to a whole plate. Any other block is
margin, laid cell by cell as Blades lays it, so the shore, the streams
and the falls are what they were. Down and not to the nearest, because a
ramp over a terrace runs from the level above to a lip a cell over the
terrace: with levels taken down it is half a cell over the ground it
stands for on average, and with levels rounded a cell and a half. A
block is rock where a fifth of its cells are rock, and bare soil where a
third are bare: a cliff's steep cells are a band a cell or two wide along
its face, so at a half or a third a rock face showed as the brown sides
of grass blocks.

**Ramps.** From each grass block that steps down a plate or two to the
next block along x or y, a ramp is proposed down that way. Its length is
the terrace it runs down onto, from the step to the terrace's far edge,
where the next step is: so a gentle slope, with wide terraces, has long
gentle ramps, and a steep one short steep ones. A terrace one block wide
is too short for a ramp's slope, so the ramp takes the next terrace as
well and falls two levels. At most four studs, the longest the community's
terrain tool (`heightmap2brz --rampify`) lays: a longer ramp a plate tall
slopes at under 4 degrees and covers level ground with speckle. At most
three plates tall, 45 degrees over two studs; steeper ground stays a step
of plates. The ramp's studded flat is the upper block, its slope the
blocks after it, and it lands on the last. Ramps are placed a way at a
time, each where its slope's blocks are still free; one whose flat block
is already another's flat (a hill's corner block, wanted by a ramp along
x and one along y) is laid as its slope alone, a microbrick wedge of the
same profile on a lip a cell tall.

**Corners.** Where the ramp down along x from beside a corner block and
the one down along y from its other side would cross, from one level to
one foot, the game's inner corner (`PB_DefaultRampInnerCorner`) takes
their place: its two flats are the two upper edges, a stud wide, and its
valley the blocks between. Where a ramp along x and one along y run down
from one block, the lower terrace leaves a square notch between their
open sides. There is no outer corner ramp in the game, so the notch is
filled by a microbrick outer corner wedge (the hip) on a lip a cell
tall, sized to the two ramps' slopes in whole studs. Its surface falls as
the further of the two ways does, so its two faces carry on the two
ramps' slopes exactly. A stepped plate there would leave both ramps'
triangular sides open, and two ramps cannot meet in a mitre, their ends
being square.

**The lip.** The game's ramp ends in a lip a cell tall, half a plate, so a
ramp landing on the plate below would leave a half-plate step. On the
block each slope lands on, an apron carries it down: a microbrick wedge
a stud long and a cell tall, a valley where slopes land from two sides
and a hip where only a corner does. For a ramp a plate tall and two
studs long the apron is exactly the slope continued; for a steeper ramp
it is a gentler toe. Sinking the ramp a plate leaves a dip a cell deep in
front of it instead, and a ramp a cell shorter is no size the game makes.

**Rock.** A block of rock is a column of grey plates in beds two plates
thick under a ledge plate; a block of grass or soil beside rock is grey
under its top plate, a lip of turf on the face. Where a block stands two
plates or more over its neighbour and either is rock, the face is, by a
throw of its own: a grey ramp down it, two studs long or three where the
ground under it runs on level, as tall as the face up to six plates and
a plate under the top one time in three; a microbrick wedge of rock a
stud across, from a plate tall to all but a plate of the face, leaning
on its foot; or a plain step. The pieces are a stud or more across and
several plates tall, so the crags read at the scale of the plates.

**The surface.** Each cell's top is set to the plates' surface: a plate's
top, or a slope's height at the cell's middle, to the nearest cell, and
half way to the cell under it. Plants, reeds and stones stand on the top,
so a plant stands on a plate, and on a slope within half a cell of it.
Cells under a ramp, a wedge or an apron are marked, and no reed stands
on them or leans over them: a reed's blades are a cell wide and would
stand in the slope or over a gap. The ground's own tops are kept, and the
next build starts from them, so that a touch works on the ground and not
on its plates; the cells whose surface or column changed are the ones
whose reeds are asked again.

**Laying.** A tile lays the columns and pieces whose first cell is in it,
so a column or a ramp reaching into the next tile is laid whole by one.
A tile's columns are joined into the largest boxes of whole studs and
plates, a colour at a time, greedily from the top down as the water is;
its ramps side by side with one length, height and turn into one wider
ramp. The microbrick wedges and lips go into the tile's microbricks and
are joined with them. `pattern::joined` keys on a brick's corners and
colour, so it never joins a brick that is one of the game's pieces: a
studded plate joined to a plain cube of its colour would gain or lose
its studs.

The landscape of the styles prototype (Randomize seed 4 on 180 by 120,
rough 40, river and pond 150%, Cliffs 2, no plants) is 57,435 bricks
in Blades and 4,170 in Studded plates, 0.073 of them; with blades by
the water 7,481, and with tufts here and there 5,992. The microbrick
styles prototype's Plates, green caps with no ramps, was 0.15.

##### Tiles

The lawn is built in tiles of 32 cells by 32. A tile's bricks follow
from the ground of its own cells and of the cells a little way round
them (one cell for the soil, three for stones, a blade's reach for
blades) and from nothing else. The tiles are shared out over the
processor's cores and put end to end in their own order, so the bricks
are the same on any number of threads. A touch of the brush changes the
bricks of the tiles it reaches and of no others, which the editor uses
to give the graphics card only those tiles of a very large lawn. Water
and reeds belong to no tile: a pond's water is joined whole, and a reed
is a dozen cells across with its leaf.

##### What is kept from one build to the next

Every touch of the brush builds the lawn again, and a touch changes the
ground only within its range. The last build of a lawn is therefore kept
([core/src/grass/kept.rs](../core/src/grass/kept.rs)), and the next
build works out what the touch changed. A lawn 600 cells by 480 then
takes 4 to 6 ms a touch where it took 38
([performance.md](performance.md#a-lawn)).

The ground's heights are kept with the touches they were made from. The
touches that differ are what is left of the old list and the new once
the touches both begin with and the touches both end with are taken
away. A cell that none of them reaches has the same touches reaching it
in the same order as before, so its height is the one kept. A cell that
one of them reaches is worked out again from the floor. Where touches
were only added to the end, as a stroke adds them, the new ones are
applied to the height kept, which is the same arithmetic in the same
order (`Ground::after`).

Each tile's bricks are kept with what they were laid from: the ground
of the tile's own cells and of the cells round them, as far as a blade
reaches and three cells more, the reeds over the tile, and the lawn's
settings. A tile is laid again unless all of that is, number for number,
what it would be laid from now. Comparing a tile takes a few
microseconds and laying one takes half a millisecond.

A tile is laid from the piece of ground kept with it and from nothing
else, in a build from nothing as in any other (`Ground::cut`). A kept
tile therefore cannot depend on anything the comparison leaves out, and
a lawn built from what was kept is the bricks of a lawn built from
nothing, in the same order. The other design marks the cells a touch
changed and reuses the tiles whose cells are unmarked. It compares less,
and it is right only while every change to the ground remembers to mark.

Water and reeds are settled over the whole lawn. The tufts where a reed
may stand are kept, and asked again only in the cells that were worked
out again. Which of them carry a reed is decided afresh each build,
since a reed gives way to the reeds before it, and that costs by the
number of reeds. The water is joined into boxes again only when a cell
of water has changed.

With raised ponds the flood is made again at every touch, because a
hollow anywhere may change where water stands. Its samples of the ground
are kept as the cells' heights are. If the water comes out where it
was, the cells worked out are still only those the touch reaches. If it
moved, every cell is worked out again and the tiles are compared as
before.

Four lawns are kept at most, in 192 megabytes at most, and the lawn
built longest ago is dropped first. A lawn 600 cells by 480 takes about
45 megabytes. A build takes its lawn out of the store and puts it back
when it is done, so a build on another thread never waits for it. Two
threads that build the same lawn at once both get the same bricks, the
second from nothing.

##### Which part a brick is

Each brick comes with the number of its part: soil, sand, the bed, a
stone, water, one of the three greens, the darker soil of a cliff, one
of three greys of rock, a ledge, or white water. The colours go by that
number. The game's file gives each brick a flag for what it stops (the
player, weapons, interaction and physics), and the bricks of the blades
are written with the first, second and fourth off, so a player walks
through the grass and stands on the soil. A brick's part is asked of the
lawn by where the brick is (`grass::Model::part`), since a brick cut by a
join is a piece of one of the lawn's bricks and has no number of its own.
A form joined into a lawn asks how far a place is from the lawn's bricks
(`grass::Model::distance`), as it does of furniture.

##### A lawn saved before

(A save from before the save format had a version, 2026-11-17, is now
refused whole, a lawn's among them. This records what the change did to
a lawn while such saves were still read.)

The form was kept as it was, in the same words, so a lawn saved when
grass was fitted opened. Its ground is the same ground, and it has no
cliffs, since the number that sets them was 0 in every lawn saved
before. A lawn saved with two pond levels has its raised ponds each at
its own height now, where they shared the lowest, and its streams are
three cells wide where they were six. Its paint had eight colours, and
was given the six for cliffs and white water from the set its eight
belonged to. Its blades are the
same number of tufts on the same grid, and each is in another place with
another height, since their numbers are worked out differently. Its
reeds are thinner in the stem and stand in other places along the same
margins. The edge of the soil follows the lawn's outline cell by cell,
where the fitted soil reached about two cells past it. A flat lawn with
a pond dug in it has soil two cells thick everywhere, where the fitted
one hung a cell lower over its whole area once any of it was dug.

#### Trunks on the lattice

A round trunk fitted cell by cell is ramps and steps that change from one
layer to the next, because a circle crosses every cell differently. The
trunks of the pine and of every broadleaf tree are now eight-sided and
upright, in lengths each of one size all the way up. The size $`r`$ of a
length is rounded to a whole number of cells and a half, which puts its
four straight faces on the grid's own planes, since the trunk stands in
the middle of a cell. Its four slanting faces lie where the distances out
along x and y sum to the whole number nearest $`r\sqrt 2`$, so they run
through cell corners. Every layer of a length is then the same, each face
is one tall brick and each corner one tall ramp, and there is a step only
where the trunk changes size. An oak's trunk between its roots and its
fork was some hundreds of bricks and is under forty. The trunks no longer
lean or crook by the fraction of a cell they did, which could not be seen
as a lean and was a step every few cells. Limbs are still fitted cell by
cell.

Where one length is wider than the next above it, its top slopes in to
the narrower size over five cells of height for each cell of width, or
over the whole length if that is shorter. A broadleaf trunk of thickness
$`g`$ at height $`z`$ has the size

```math
g\,\bigl(1 + f\,\rho\,e^{-z / h g}\bigr)
```

with $`\rho`$ the kind's share of roots, and $`f`$ and $`h`$ the kind's
flare and the thicknesses of height it dies away over. Buttress roots are
ridges 0.3 of the trunk thick that run down that flare (no higher than
half way to the fork) and out along the ground, and a kind with
$`\rho < 0.7`$ has none. Each kind's foot was set on pictures the user
judged on 2026-11-18:

| Kind | $`f`$ | $`h`$ | Ridges reach, thicknesses out | Ridges start, thicknesses up | Foot laid |
|---|---|---|---|---|---|
| Oak | 0.36 | 2.2 | 1.1 to 1.25 | 2.4 to 3.4 | sloped |
| Beech | 0.22 | 2.2 | none | none | sloped |
| Cherry | 0.22 | 1.5 | 1.1 to 1.25 | 1.6 to 2.2 | held |
| Scots pine | 0.22 | 1.5 | none | none | held |
| Willow | 0.36 | 2.2 | 1.55 to 1.95 | 2.4 to 3.4 | stepped |
| Birch | 0.36 | 2.2 | none | none | stepped |

A stepped foot is laid in lengths of one size, as the rest of the trunk
is. A held foot is held, below three thicknesses up, to one step of the
lattice over the trunk's size at that height, because the sizes go in
whole cells of radius: without the hold, a thin trunk one step wider at
its foot was 1.4 to 1.7 times as wide there however little it flared. A
sloped foot is one length whose size falls evenly from the ground to the
trunk's size half way up, over at least the trunk's own radius of height.
Held, an oak's flare was squeezed into its bottom four layers under a
straight trunk, which the user saw as a post on a plinth with a ledge
round its top; sloped, it widens by a cell every five or six layers all
the way down.

Two tests hold the feet. The first holds each kind's foot to 1.3 times
its width half way up its clear trunk, more by the taper of a paraboloid
stem between the two heights and by one size of the lattice at the least.
That is the stump ratio foresters measure, 1.1 to 1.25 times the width at
breast height (Wharton's stump equations,
[USDA NE-322](https://www.archive.org/download/predictingdiamet322whar/predictingdiamet322whar.pdf)),
with room for the root collar. The feet the user preferred as they were
have limits measured on them instead: the coconut palm 1.4, the oak 1.55,
the willow 1.65 (its ridges 2.2 across) and the date palm 1.7. The second
test finds a plinth: a trunk a cell or more wider at its foot must widen
over at least three quarters of its own radius of height. It is read from
the trunk's eight-sided lengths and not from its cells, in which a slope
of one cell in five and a step look alike.

A tree that keeps its stem narrows to 0.78 of $`g`$ at its fork,
and the limbs there share that section by da Vinci's rule. A beech, a willow and a cherry do not divide at one place. Above the
fork the stem goes on for 5.5 (beech) or 3.6 (willow, cherry) of the
trunk's thicknesses, and the limbs leave it one after another along that
length. With the limbs still to leave having radii $`r_k`$, the stem at
any height has the radius

```math
\sqrt{\textstyle\sum_k r_k^2}
```

so it thins at each limb by da Vinci's rule and ends as the last of
them. Their trunks are also 0.83 of the thickness their crowns are grown
from (a birch's 0.71) and narrow by a seventh from foot to fork. Before
this, six or seven limbs left one point, each under two fifths of the
trunk's width, so a wide column ended in a collar with thin wood on top.

An oak does divide at one place. Its limbs leave the top of its trunk
each with its outer side flush with the trunk's: a limb of radius $`r`$
starts $`s - r`$ from the axis, where $`s`$ is the trunk's size at its
top on the lattice, and the collar between the limbs starts at $`s`$.
Until 2026-11-18 the five limbs left from the axis, each under half the
trunk's width, with a collar three quarters of it. The trunk's top was
then level round them for a cell and a half to two, a shelf where the
trunk ended and the branching began, at every size and thickness. A test
reads the solid from a thickness below the fork to half a thickness
above: the trunk's mean reach never draws in by 0.8 of a cell from one
layer to the next, and under a fifth of its section is level on top.
Only each limb's first point moves, after the crown is grown, so every
seed keeps its crown.

A pine's decorations are parts of the same solid
([core/src/tree.rs](../core/src/tree.rs), `pine`). Baubles are balls of
radius 1.9, 2.4 or 2.9 under the end and the middle of a bough, taken in
the order of a number hashed from each place, so asking for more keeps
those already hung, and one within a cell of another is left out. Tinsel
is one chain of round lengths wound down the outline of the boughs' ends,
a turn for every 17 cells of fall, hung at six places a turn and sagging
2.5 between them. A light is a box two cells each way standing on the
grid, and a candle's flame a box one by one by two, so each is fitted as
one brick and carries one light. Each kind of decoration has a part
number of its own that shares a colour with one of the plant's eight,
and the file's writer makes metal and lights by that number, whatever
colours the player has chosen. **Trunk
width** multiplies $`g`$ by 0.5 to 2 before any of this, so the flare, the
ridges and the limbs all follow it; the flare's height stays that of the
usual trunk when the trunk is made fatter, and no trunk is made under
1.6, which is the least that is still eight-sided. A pine's and a palm's
thickness are multiplied the same way, a palm's rings and swollen foot
being so many of its thickness. Before this
the sizes met in square steps and the buttresses were stout cones that
ended against a trunk that had hardly widened, which read as a post in a
collar.

#### More trees, bushes and flowers

<img src="images/tree-willow.png" width="330" alt="A weeping willow in bricks: a short stout trunk, spreading limbs, and curtains of thin green strands hanging from every branch end nearly to the ground"> <img src="images/tree-scots-pine.png" width="330" alt="A Scots pine in bricks: a tall bare eight-sided trunk and at its top a flat broken crown of dark needles in plates on orange limbs">

A birch, a willow and a Scots pine are the oak's rule of forking with
other numbers, as the beech is, and each has something of its own.

- **Birch** ([*Betula pendula*](https://en.wikipedia.org/wiki/Betula_pendula)):
  a stem a third as thick as an oak's for its height that runs to three
  fifths of the tree's height, narrowing to half its thickness, and only
  there divides in three. Its limbs leave the stem one after another
  from about a third of the way up, each turned from the last by the
  golden angle and half as thick as the stem where it leaves. They climb
  at 23 to 43 degrees from upright and end in small tufts with short
  hanging shoots. The bark is white on the stem and on every limb more
  than a cell thick, and smooth noise stretched sideways marks it with
  black bands.
- **Cherry** ([*Prunus serrulata*](https://en.wikipedia.org/wiki/Prunus_serrulata)):
  a short trunk that forks at 15% to 20% of the height into limbs that
  leave at 57 to 80 degrees from upright and turn up only a little, in a
  crown wider than it is tall. It carries no masses of leaves. Every
  branch under 5.5 thick has a loose cloud of small balls of blossom
  round it, each 1.6 to 2.7 in radius and scattered up to twice a leaf
  mass away, flattened to 0.45 in height. Of twenty balls nine are the
  middle pink, five white, four the deep pink, one a dark bud and one a
  bronze young leaf. Every third layer of the trunk is a pale band, broken
  by noise, for the lenticels of cherry bark. Fallen petals are flat
  drifts on the ground, thickest under the middle of the crown.

<img src="images/tree-cherry.png" width="330" alt="A cherry in blossom in bricks: a short dark banded trunk forking low into wide limbs, small pink and white clusters along the dark branches with gaps between them, and petals scattered on the ground"> <img src="images/tree-birch.png" width="330" alt="A birch in bricks: a slender white stem marked with black, white limbs leaving it at intervals, and small tufts of leaves with hanging shoots in a tall narrow crown">
- **Willow** ([*Salix babylonica*](https://en.wikipedia.org/wiki/Salix_babylonica)):
  from every branch end three to six strands of leaves go out a little
  and then straight down, each for 45% to 97% of the way to the ground.
  The tufts at the ends are small, so the curtain is the tree.
- **Scots pine** ([*Pinus sylvestris*](https://en.wikipedia.org/wiki/Pinus_sylvestris)):
  the trunk divides more than half way up, the limbs leave it nearly
  level and wander, and the needles are plates a third as high as they
  are wide on the ends of the branches only. It is grown by forking and
  not by the pine's tiers because an old Scots pine has lost its tiers.
- **Beech**: its tufts are now 0.42 as high as wide, and the smaller tufts
  of a mass stand a quarter as far above and below its middle as an
  oak's, so the leaves lie in level layers.
- **Date palm** ([*Phoenix dactylifera*](https://en.wikipedia.org/wiki/Date_palm)):
  the coconut palm in other proportions. The trunk is 1.55 times as
  thick, upright, and steps out twice as far at each ring, for the stumps
  of cut fronds. The fronds leave the crown at every angle from upright to
  hanging, bend less than a third as much, and carry shorter leaflets held
  up in a V.

<img src="images/plant-yucca.png" width="330" alt="A yucca in bricks: a rosette of pointed sword leaves, upright in the middle and lying out at the edge, with a tall stalk of cream bells"> <img src="images/plant-bed.png" width="330" alt="A bed of mixed flowers in bricks: tulips, daffodils, daisies and peonies of different heights in pink and yellow">

- **Cypress** ([*Cupressus sempervirens*](https://en.wikipedia.org/wiki/Cupressus_sempervirens)):
  tufts set up a spindle by the golden angle, each stretched to 1.7 times
  as tall as wide, so the outline is ribbed with upward strokes. The
  spindle is widest three tenths of the way up and comes to a point.
- **Yucca** ([*Yucca filamentosa*](https://en.wikipedia.org/wiki/Yucca_filamentosa)):
  blades from one crown, a golden angle apart. The blade of age
  $`\alpha`$ leans $`0.1 + 1.6\,\alpha^{0.8}`$ radians from upright, so
  the youngest stand and the oldest lie out. A blade is two ribs that meet
  at its tip. In flower it has a stalk of hanging bells as tall again.
- **Daisy**: a sunflower's head made small and simple, with one row of 13
  or 21 rays laid nearly flat and a disc a third of the head's width.
- **Daffodil** ([*Narcissus pseudonarcissus*](https://en.wikipedia.org/wiki/Narcissus_pseudonarcissus)):
  six petals in a flat star and a trumpet standing out of their middle,
  facing sideways. The trumpet is a ring of ten ribs round an empty
  middle that lean outwards at the mouth, with a heart of another colour
  down it. At the usual size it is five cells across, and its hollow is
  one cell.
- **Bed of mixed flowers**: tulips, daffodils, daisies and peonies in
  turn, scattered over a round bed by Vogel's model. Each is grown as it
  is alone and set down in its place. They share the bed's colours part
  for part, so a bed is a few colours that go together.

#### A single flower

<img src="images/plant-rose.png" width="330" alt="A single red rose in bricks, most of the way open, seen from above and to one side: a furled heart, cupped petals round it in two tones of red with lighter edges, the outer ones with their lips rolled back, and green sepals under it"> <img src="images/plant-rose-lying.png" width="330" alt="The same rose tipped over on a short stem, with three loose petals lying on the floor beside it">

A single flower is one bloom with no plant under it, 48 cells across when
full blown, where a peony's bloom is 20. It exists because a rose cannot
be built smaller. A rose is told from other flowers by separate petals
furled round a heart, and at five or six cells across those petals are a
ball with a heart, which is why the rose bush was taken out. The kind
offers a rose, a water lily and a gerbera
([core/src/tree/bloom.rs](../core/src/tree/bloom.rs)).

All three are built from one part, the petal, a sheet 1.9 cells thick. A
petal is ribs side by side, 1.25 cells apart, and each rib is a chain of
round cones, so the sheet is a union of exact distances (section 5). A
sheet with a distance function of its own was the alternative. A sheet
bent three ways has no exact distance in closed form, and an approximate
one must be scaled down to stay under the truth, which is what made
noise on an oak's leaves cost four times as much as balls.

A rib is followed out from the petal's root by its heading
$`\theta`$, the angle between the rib and the bloom's axis. Let $`s`$ be
the share of the way along the rib, and $`w`$ the rib's place across the
petal, 0 for the middle rib and $`\pm 1`$ for the two edges. Then

```math
\theta(s, w) = \rho + (\lambda - \rho)\left(1 - \min\left(1,\ \frac{s}{0.4}\right)\right)^2 - \kappa\,s^2 + \ell\,(1 + e\,w^2)\,\max\left(0,\ \frac{s - 0.66}{0.34}\right)^2 + f\,w^2 s
```

Each number is one feature of the petal. It leaves the heart at the angle
$`\lambda`$ and has turned to $`\rho`$ by two fifths of its length, which
gives a cup its rounded bottom and its side. A petal that left at the
angle it ends at, as the first version did, made the bloom a funnel.
$`\kappa`$ turns the petal in over the top and is what closes a bud.
$`\ell`$ rolls the last third out again as a lip, more at the edges than
in the middle by $`e`$, and $`f`$ lifts the edges off the petal behind.

Across its width a petal is an arc. A rose's petal is curved as a cone
about the bloom's axis is curved where the petal stands: at the distance
$`r`$ from the axis, to the radius $`r / \cos\theta`$. A narrow petal
near the axis therefore goes most of the way round it, which is the
furled heart, and a petal lying out level is flat. A water lily's petals
and a gerbera's rays are curved to a radius of their own and are hollow
like a boat.

A rose is the high-centred double bloom of a hybrid tea. Four facts
about it are built.

- It has few, large petals for a double rose. The American Rose Society
  calls 17 to 25 petals double and 26 to 40 full
  ([rose forms and petal counts](https://www.marinrose.org/?p=487)), and
  **Petals** gives 10 to 30. The inner petals of a double rose are
  stamens made over into petals and are smaller
  ([Dubois et al. 2010](https://doi.org/10.1371/journal.pone.0009288)).
- Its innermost petals stay furled and stand as high as the open ones
  round them
  ([rose shapes](https://garden.org/ideas/view/Calif_Sue/1187/An-Explanation-of-Rose-Shapes-and-Types/)).
- Its outer petals roll their lips back, and the roll draws each lip to
  points. Zhang, Cohen, Moshe and Sharon
  ([2025](https://doi.org/10.1126/science.adt0672)) show that a growing
  rose petal relieves the strain in its margin by rolling it into cusps.
  Here the edges of a lip roll 1.8 times as far as its middle.
- Five sepals lie against the bud and turn back under the open bloom.

The petal numbered $`k`$ of $`N`$ has the place $`t = (k + \tfrac12)/N`$,
0 for the innermost and 1 for the outermost, and stands at the angle
$`k \cdot 137.5^\circ`$ round the axis. The golden angle is a choice
here and not a measurement of roses. It is the one turn that keeps every
petal out from behind the last at any number of petals, as in the peony.
With $`R`$ the spread, a petal is $`(0.83 + 0.18\,t)\,R`$ long and
$`(0.30 + 0.70\,t)\,R`$ wide at its widest, so the outermost are as wide
as they are long. A petal's size does not change as the bloom opens,
because a real petal's does not. With $`o`$ for **How open it is**, the
petal has opened by the share $`q = o\,(0.3 + 0.7\,t)`$, so the heart
opens last and least, and

```math
\lambda = 0.3 + (1 + 0.1\,q)\,t, \qquad \rho = q\left(0.2\,u + 0.7\,q\,u^{1.6} - 0.05\right), \qquad \kappa = 0.08 + (1 - q)^{1.5}\,(0.5 + 0.6\,t), \qquad \ell = q^{0.8}\,\max\left(0,\ \frac{t - 0.45}{0.55}\right)^{1.2}
```

in radians, with $`u = \min(1,\ t / 0.8)`$, $`e = 0.8`$ and
$`f = 0.45\,q\,t`$. At $`o = 0`$ every petal turns in. The outermost,
held close to the axis, wrap half way round the rest and over the top,
and the bud is a closed egg 16 cells across and 24 tall. At $`o = 1`$
the outer petals lie out with their lips rolled under, the bloom is the
spread to each side, and above 88% the heart shows its stamens. The
outermost fifth of the petals open alike, because one petal further out
than the rest made the bloom lopsided from above.

<img src="images/plant-rose-bud.png" width="220" alt="The rose in bud: a closed egg of dark red petals, pointed at the top, with five green sepals lying against it"> <img src="images/plant-rose-full.png" width="330" alt="The rose full blown, seen from above and to one side: wide outer petals lying out with rolled lips round rings of cupped petals and a small open heart">

Petals in turn have two tones. A petal overlaps the third and the fifth
after it and never the next, so two petals that touch always differ, and
the eye parts them as it does by their shadows on a real bloom. One tone
for the inner half of the petals and another for the outer was tried
first and parted nothing, because every petal lay against others of its
own tone. The margin of every petal has a third, lighter colour, and the
lowest quarter of the inner petals a fourth, darker one, seen only down
inside the bloom.

A water lily ([*Nymphaea*](https://en.wikipedia.org/wiki/Nymphaea)) is
the same machinery with other numbers: 14 to 36 narrow petals, widest
low down and tapering straight to a point, with no lip. The outermost
lie out level and each round inside stands more upright, about a cushion
of stamens set by Vogel's model. It has four sepals.

A gerbera ([*Gerbera jamesonii*](https://en.wikipedia.org/wiki/Gerbera_jamesonii))
is two rows of 13, 21 or 34 rays round a disc of seeds, the disc darker
in its middle. The rays are spaced evenly and not by the golden angle,
because a row has no round behind it to stay out from behind. Each ray is
narrow enough to leave air between its end and the next. Wider, the rays
were a dish.

<img src="images/plant-waterlily.png" width="330" alt="A white water lily in bricks: pointed petals in a star, the outer ones lying out and the inner standing, round a yellow heart"> <img src="images/plant-gerbera.png" width="330" alt="A yellow gerbera in bricks seen from above: two rows of separate rays, the inner row orange, round a brown disc">

A dahlia was built and taken out. Its petals are many and small, and at
this size sixty of them four cells wide were told apart from the side
and were confetti from above.

**Tilt** and **Turn** are grown into the bloom. It is grown along +z
and every part is then turned about the middle of the bloom: tipped over
by the tilt towards +x, then turned about the upright. A round cone or a
ball turned is the same solid elsewhere, so its distance stays exact,
and the fitter lays the bricks on the grid as it does for any plant. The
bloom is then moved straight up or down until its lowest point touches
the floor, so it rests on its petals, its sepals or its stem and is
never below the floor of its point. The form's 24 quarter turns (section
8) cannot lay a rose down at a slant, and a grid at an angle turns every
other form on that grid with it. A bloom tilts to 90 degrees, which is on
its side. The quarter turns give the rest.

Fallen petals are petals of the same shape laid on their backs on the
floor, three to five of them, on the side the bloom faces.

At the usual size, 48 cells across full blown:

| Flower | Parts | Bricks | One thread | 16 threads |
|---|---|---|---|---|
| Rose, in bud | 4,289 | 1,757 | 0.52 s | 0.32 s |
| Rose, 60% open | 4,570 | 3,886 | 0.66 s | 0.21 s |
| Rose, full blown | 4,577 | 6,898 | 0.71 s | 0.14 s |
| Water lily, 60% open | 2,101 | 4,332 | 0.36 s | 0.15 s |
| Water lily, full blown | 2,073 | 4,140 | 0.34 s | 0.08 s |
| Gerbera, 60% open | 2,055 | 3,430 | 0.27 s | 0.08 s |
| Gerbera, full blown | 2,055 | 2,252 | 0.28 s | 0.09 s |

A bud takes as long as an open bloom for a quarter of the bricks, and
gains least from threads. Its 4,289 parts lie on one another in a
sixth of the room, so each sample has more of them to be compared
with. Where a bud's time goes was not measured further.

#### Cacti and succulents

Nine kinds, chosen by the user from the thirteen the plan proposed
(2026-11-18), are grown by four builders
([succulent.rs](../core/src/tree/succulent.rs)).

**A ribbed stem** (saguaro, organ pipe, barrel, the candelabra's
branches) is the union of a core as thick as its grooves and one round
cone tube along each crest. A radius modulated by angle,
$`r(\theta) = R(1 - a + a\lvert\cos(n\theta/2)\rvert^p)`$, was proposed and
not used: as a distance its slope is unbounded at a groove, and the fitter
skips space by trusting distances. With $`n`$ tubes of radius $`\rho`$
whose middles are $`c = R - \rho`$ from the axis, the outline half way
between two crests is at

```math
r_{\mathrm{groove}} = c\cos\frac{\pi}{n} + \sqrt{\rho^2 - c^2\sin^2\frac{\pi}{n}}
```

and $`\rho`$ is found by halving an interval until the groove is as deep
as asked, a cell at the least. A rib reads as one when its crest is at
least 2.5 cells from the next, so a stem of radius $`R`$ has at most
$`\lfloor 2\pi R / 2.5 \rfloor`$ ribs; a kind's natural count is held to
that, and a stem too thin for three is smooth. The tubes follow the
stem's line in a frame carried along it without twisting, so a saguaro's
arm keeps its ribs round its elbow. Areoles are small pale balls a third
of a cell proud of each crest, every three or four cells, alternate
crests offset by half a step; a large stem's spines are round cones 0.9
of a cell thick, the least whose cells are one piece at any slant (a
thinner spine at a slant fitted as cells floating clear of the plant).
The saguaro's trunk is a twelfth of its height in radius, thicker than
life (about a twentieth), so that its ribs show at the sizes the editor
builds, as the user chose.

**Pads** (the prickly pear) are flattened balls at any angle, a new part:
an ellipsoid with a turn (a quaternion) that takes a point into its own
frame, where its value is the axis-aligned ellipsoid's. Turning changes no
length, so the value is still never more than the distance. Each pad bears
one to three more on its upper rim, turned 20 to 50 degrees from it and
facing a new way, none overlapping another, all within the plant's box.

**Rosettes** (agave, aloe, and the yucca as before) set leaf
$`k`$ a golden angle round from the last, at an angle from upright that
grows with its age. An agave's leaf is three ribs, the middle one lower,
so it is broad and channelled, with teeth along its edges and a dark
spine at its tip; a yucca's blade is two thin ribs, so the two are no
longer one plant in bricks. An aloe's leaves are flecked white by a rule
of colour on its leaves (value noise). The echeveria, whose leaves were
spoons of turned flattened balls, was taken out on 2026-11-19: at its
size they were a few cells long and did not read as leaves.

**Trunk** stands a yucca or an aloe on a trunk a third of its height or
more, forking one to four times by how high Trunk is. A quiver tree forks
in two each time, in a plane a quarter turn from the last, so its crown
is a dome of even tips; a Joshua tree forks unevenly into two or three
crooked arms. A smaller rosette of the kind is grown at each tip and moved
there, as a bed's flowers are. At Trunk 0 the yucca is grown by the code
it always was, and is the same bricks.

#### Fungi

Four kinds ([fungus.rs](../core/src/tree/fungus.rs)): the fly agaric,
porcini, chanterelle and bracket. The stinkhorn and the bonnet were left
out, and the field mushroom, morel, parasol, puffball and shaggy ink cap
were built and taken out on the user's seeing them (2026-11-19). A save
naming one of those reads as the kept kind nearest it, a porcini or for a
morel a chanterelle, through a list of retired words beside the kinds'
own; a client asking for one over MCP is refused with the word to send. A mushroom is round about its
stem but for its gills, warts and scales, so its cap, ring and bulb are a
second new part: a round cone in the half-plane through an axis, spun
about the axis. Its distance is the section's, which for a solid of
revolution is the true distance, so it is exact as a round cone is. A cap
is a chain of these along the middle of its flesh, each as thick as the
flesh is there:

```math
z_{\mathrm{top}}(r) = H\sqrt{1 - (r/R)^{\alpha}}, \qquad z_{\mathrm{under}}(r) = -B\sqrt{1 - (r/R)^2} + U\,(1 - (r/R)^2)
```

with $`R`$ the cap's radius, $`H`$ its height, $`\alpha`$ from 2 (a dome)
to 4 and more (a flat disc), $`B`$ how far a button closes round the stem
and $`U`$ how far an open cap's underside rises to it. Bend, the stage,
moves these numbers: a fly agaric's cap is a closed ball at 0, a dome, and
flat with an upturned margin at 100. A stack of flattened balls and a
chain of round cones up the axis were the two ways to make a cap from the
parts there were: the first is not a lower bound on the distance once
stacked, and the second swells a flat cap into balls as wide as it. The
plan proposed the Revolve form's lathe fitter; it fits a form's whole
solid, where a cap is one part of a plant among its gills and warts,
fitted cell by cell. A spun part's axis is the stem's own at its top, so a
leaning mushroom is built the same way.

A thin skin of the cap's colour is laid along its top and one of the
gills' along its underside, so a cell at either face takes that face's
colour. From a radius of 10 the gills are sheets one cell thick, one cell
apart at the margin, so the margin holds $`N = \lfloor 2\pi R/2 \rfloor`$;
only those that fit round the stem at that spacing run all the way in,
and the rest are shorter, in up to three series (half way, a quarter, an
eighth), and at most 4.5 cells deep. Over a radius of 40 the cap is its
two skins over a hollow, so a giant's bricks grow with its surface: a fly
agaric 250 tall is about 160,000 bricks and four seconds, most of them
the two faces of a cap 234 microbricks across. Gills as deep as a fifth of
the radius were 256,000. Warts are spread over a cap by
Vogel's model and cones on a giant. A bracket's shelves
are turned flattened balls, banded in growth zones on top and with pores
underneath by colour. A bracket with no stump is cut off at the high y
side of its box by a plain maximum with a half-space, which keeps the
value under the distance.

A fungus is one alone, or for a count over one a troop. Each mushroom's
height is drawn from 0.55 to 1 of the plant's, and its cap follows its
height in its kind's proportion. They are placed by dart throwing, a
Poisson disc sampling: a place is kept only if its cap's middle is at
least the two radii, a seventh more (a chanterelle's wavy margin) and two
cells (the fitter's bricks reach half a cell past a surface) from every
cap already placed. Half the darts land near a mushroom already standing,
so a troop has clusters, and half anywhere within its reach, which starts
at the spread asked for or the room the caps need at half the area,
whichever is larger, and widens by a tenth whenever sixty darts fail. So
the count works on its own and caps never touch. The troop's stage comes
from its seed, and each mushroom's is that plus a slow wave across the
troop and a little of its own, so neighbours are alike and a troop mixes
buttons and open caps. A clump, a fairy ring and a stage slider were
built and taken out (the user, 2026-11-19: confusing), as was a porcini's
net drawn in colour, too fine to see.

#### Small flowers

The user built small flowers and sunflowers in the game as models to
match (2026-11-18). Measured from their files brick by brick, the flowers
stand 6 to 13 microbricks tall, ten heads in 15 by 21; a head is one
microbrick thick and two across (four wedges round a point) or three
(four longer wedges round a middle); a leaf is a pair of wedges side by
side, two wide and one to four long, slanting up. The sunflowers stand up
to 23 tall, with heads one thick facing sideways, a two by two brown
middle ringed with orange petals and paler tips, and leaves three to eight
long. Their colours were read from the files too.

A daisy, daffodil, tulip, peony, petunia or bed under 20 cells tall, or a
sunflower under 32, is built that way ([small.rs](../core/src/tree/small.rs)).
Every part is placed on the lattice of cells and is as thin as the user's:
a stem is a round cone of radius 0.55 standing in the middle of its cell,
which takes the cells its line runs through and no others; a leaf is a
turned flattened ball two cells wide and one thick; a head is a flattened
ball centred on a cell or on the corner of four, so it covers three or two
cells across. The flowers stand on a lattice of places a head's width and
a cell apart, so no two heads touch. The full-size flowers' parts are two
cells thick at the least, and under 20 cells tall they were blobs on
sticks. A plant in a pot is grown as it was before (`Model::in_pot`):
pinned brick for brick, a tulip in a small pot came out small, and was
caught.

#### The climbing vine

The user's Creeping Vine prefab, measured the same way, is 88 microbricks
tall: one stem at its foot, narrow for its lowest third (8 to 27 across)
and spreading to 55 by 67 between a half and four fifths of its height,
drawn in again at its top, one green all through. Its leaves, flowers and
stems are the game's fixed fern, flower, branch and octagonal plate
bricks, which the editor cannot draw, so here they are microbricks and
wedges ([vine.rs](../core/src/tree/vine.rs)).

Shoots grow step by step: each rises, wanders, and now and then puts out
a side shoot, less often the deeper it is, until it reaches the top or the
outline measured from the prefab. A side shoot heads outwards until it
nears the outline; without that each turned up at once, and a vine on a
wall was a column one stem wide. On a wall every shoot keeps to the wall's
face and its leaves stand in front; round a post the shoots wind up its
surface and lean out from it as the vine spreads.

#### One colour for each part

Every part carries a number: the trunk or stem, leaves, leaves in shade,
new growth, limbs, and then petals, blooms and the heart of a flower. A brick takes the number of the part its middle
lies deepest in, and the colouring **As the pattern has it** paints it
(section 7.9, Colours by feature).

Some numbers are decided from the tree as a whole. On a pine, needles
with open air a cell and a half above them are the top of a bough. They
have a number of their own, which the natural sets of colours paint a
paler green and the snowy sets paint white. On an oak, leaves with open
air above them are light and leaves with open air below them are dark,
with the boundary made uneven by smooth noise. The oak's leaves were first
lit by where each brick lay in its own ball of leaves. Every ball was then
light on top and dark underneath, and a mass read as the balls it was
made of.

The fitter merges cubes into the largest boxes it can and knows nothing
of colour, so one box may run from a bough's bark out into its needles.
After the fit, every cell of every box is asked its number. A box of one
number is kept, and the cells of the others are merged again number by
number. No brick is of two colours.

#### Finding the parts near a sample

A fit of a tree asks for the distance at some ten million samples, and a
pine has five thousand parts. Comparing every sample with every part
would take minutes. The parts are filed in a uniform grid of buckets one
cell wide. A bucket lists the parts that come within 0.9 of a cell of it,
which is as far as the fitter looks from a cell's corner before it calls
the cell empty or full (section 7.1). A sample reads its own bucket's
list, which holds six parts on a pine, and takes the least of their
distances.

Two details make that sound and quick. An empty bucket has to answer with
a distance too, and the answer must not exceed the truth, because the
fitter skips a whole block of cells whose middle is far enough from the
surface. A second grid four times coarser records how many coarse buckets
lie between each bucket and the nearest part, and an empty bucket answers
with that gap. And a sample well inside one part stops looking: its depth
in that part is no deeper than its true depth, which is all the fitter
asks of a point inside.

The bucket size was measured. Buckets four cells wide, the size a curve's
segments are filed in, listed about fifty of a pine's side shoots each,
and the default pine took 2.9 seconds. Buckets one cell wide take it in
1.0. A hierarchy of boxes round the parts would serve no better: the
parts are small and spread evenly through the crown, which is the case a
uniform grid suits, and a sample finds its bucket by three
multiplications.

#### Why the processor and not the graphics card

Nine tenths of a tree's build time is the distance function, which is
arithmetic a graphics card does well, so a version on the card was
considered. The editor draws through OpenGL 3.3 and WebGL2, which have no
compute shaders. The field would be drawn slice by slice into a texture
by a fragment shader, with the parts and the bucket grid passed in as
textures, and read back
([WebGL best practices](https://developer.mozilla.org/en-US/docs/Web/API/WebGL_API/WebGL_best_practices)).
It was not built, for three reasons.

The first decides it. Which brick a cell gets depends on which of its 64
samples are inside the tree, and some samples always lie within rounding
error of the surface. The shading languages at these versions do not fix
how a sum, a division or a square root is rounded: the rule that does
arrived with
[GLSL 4.00](https://developer.download.nvidia.com/opengl/specs/GL_ARB_shader_precision.txt),
and even it allows a multiply and an add to be fused and a square root to
be three units out in its last place. Two cards could therefore give
different bricks for one seed, and neither need agree with the processor.
A seed that names one tree on every machine is worth more than the
speed.

The core library also has to build a tree with no graphics card at all,
for tests, reports and the picture examples, so the processor's version
would exist in any case and would have to be the one the card's was held
to.

And the fitter does not ask for its samples in one batch. It asks for a
block's middle, then perhaps its corners, then perhaps 64 samples in some
of its cells, each answer deciding the next question. A card would have
to answer every possible question in advance, most of which are never
asked, or the fitter would have to be rewritten in rounds.

The scheme that would keep the bricks identical was measured before
anything was built: let the card sort cells into far, inside and near the
surface, and let the processor decide every near cell. Of a pine's 9.2
million samples, 7.5 million are the 64 inside a cell the surface
crosses, which are the ones the processor would still have to take. For
an oak it is 9.8 of 12.2 million, for a willow 6.3 of 8.0. The card could
take the other fifth at most, and those are the cheap ones, a lookup in
an empty bucket. It was not built.

The speed was to be had on the processor, and it has been. The blocks of
a fit are independent of one another, and the fitter now divides them
among threads (see [performance.md](performance.md), Threads). The bricks
are the same whatever the number of threads. On a desktop with 16 logical
cores the pine builds in 0.21 seconds in place of 1.1, which is the gain a
graphics card was wanted for, without its three costs. The browser build
has no threads and builds a pine in the one-thread time.

#### What is measured

At the usual sizes:

| Plant | Size | Parts | Bricks | One thread | 16 threads |
|---|---|---|---|---|---|
| Pine | 140 tall, 72 across | 5,495 | 33,643 | 1.1 s | 0.21 s |
| Palm | 120 tall, fronds 44 long | 1,149 | 16,753 | 0.36 s | 0.09 s |
| Oak | 110 tall, 124 across | 3,283 | 40,092 | 1.1 s | 0.22 s |
| Boxwood | 40 tall, 42 across | 1,065 | 8,513 | 0.23 s | 0.05 s |
| Beech | 140 tall, 104 across | 4,293 | 48,667 | 1.2 s | 0.25 s |
| Hedge, 72 long | 36 tall, 24 thick | 3,429 | 11,189 | 0.17 s | 0.07 s |
| Hydrangea | 46 tall, 56 across | 1,373 | 17,227 | 0.31 s | 0.07 s |
| Peonies, three | 56 tall | 1,057 | 3,751 | 0.19 s | 0.06 s |
| Petunias | 20 tall, 52 across | 387 | 5,756 | 0.11 s | 0.03 s |
| Reeds, 24 stems | 84 tall | 432 | 8,368 | 0.24 s | 0.07 s |
| Sunflowers, three | 90 tall | 659 | 8,965 | 0.23 s | 0.06 s |
| Tulips, five | 64 tall | 551 | 5,880 | 0.30 s | 0.10 s |

At 100 tall the pine, the palm and the oak take 0.58, 0.27 and 0.55
seconds on one thread. The time is nearly
all distance samples: 9.2 million of them for the pine, at about 100
nanoseconds each. Growing the tree and filing its parts takes 50
milliseconds and colouring the bricks 20.

The discrepancy of a tree is high, 15% for the pine, and it does not mean
what it means for a sphere. A spray of side shoots two cells thick has
most of its volume within half a cell of its surface, where no brick can
follow it exactly.

A tree is fitted at brick size 1, as every form is (section 9). At a
coarser size the shoots and leaflets are thinner than a brick and
vanish, and what is left is a trunk in a cloud.

A plant too large to be fitted at brick size 1 is over the limit on the
number of cells a build may span. It is then fitted at the finest brick
size that is within the limit, up to 8 (`Sizing::FinestAllowed` in
`spec/form.rs`). Refused
instead, the plant stopped growing: past some height the slider moved
and the last plant that could be built stood there unchanged. A plant
that large has parts thick enough to come through at the coarser size.

### 7.11 Mazes

<img src="images/maze-theta.png" width="340" alt="A theta maze of six rings seen from above: ring walls and spokes round a middle room, a gap in the rim, and a yellow strip from the gap along the corridors to the room"> <img src="images/maze-grid.png" width="340" alt="A grid maze seen from above: square cells about a middle room, with a yellow strip from a gap in its edge to the room">

**Maze** builds a maze to be walked through: one way in on the rim, a
room in the middle, and one way between them
([core/src/maze.rs](../core/src/maze.rs) lays it out and
[core/src/maze/walls.rs](../core/src/maze/walls.rs) builds it). There are
two kinds. A theta maze is rings of corridors about a round room, and its
walls are arcs of circles and straight spokes. A grid maze is square
cells about a square room. Both are cells with wall slots between them,
so one routine takes the walls out of both, and the two kinds differ
only in where a wall stands.

The form replaces an earlier maze generator of the author's, brickmaze.
That tool drew the walls into a picture, one pixel to a stud, walked the
picture's black pixels, and cut what it found into rectangles and
triangles. Here the walls are never a picture. A ring wall is the band
between two circles and a spoke is a rectangle, each as a formula, and
the outline fitter of 7.2 lays them, so a ring wall is long sloped bricks
all the way round with an exact outline.

#### Rings and cells

Write $`R`$ for the form's radius, to the middle of the outside wall,
$`N`$ for the number of rings and $`t`$ for the walls' thickness. The
gap from one ring wall to the next, corridor and wall together, is

```math
g = \frac{R}{N}
```

Ring wall $`j`$ is the circle of radius $`j\,g`$, for $`j`$ from 1 to
$`N`$, and the last of them is the rim. Ring 0 is the room inside the
first wall. Ring $`k`$ lies between walls $`k`$ and $`k + 1`$ and is cut
by spokes into $`n_k`$ cells of equal angle. A corridor is $`g - t`$ wide
between its walls, and the maze is refused if that is under 3 cells.

One number of cells for every ring would give slivers by the room and
halls at the rim, because a cell of ring $`k`$ is $`2\pi k g / n_k`$ long
at its inner wall. So the number grows outwards, and it grows only by
doubling. Every spoke of a ring then lines up with a spoke of the ring
outside it, and a cell has one cell inside it and one or two outside.
The first ring has the number asked for, **Cells in the first ring**, or
as many as leave 3 cells between spokes if that is fewer. From there
**Cells double** sets the rule:

```math
n_k = \begin{cases} 2\,n_{k-1} & \text{if the rule asks for it and } \dfrac{2\pi k g}{2\,n_{k-1}} - t \ge 3 \\ n_{k-1} & \text{otherwise} \end{cases}
```

Left **to keep cells square**, the rule asks for a doubling wherever
the doubled cells are still at least as long as the corridor is wide:

```math
\frac{2\pi k g}{2\,n_{k-1}} \ge g
```

Every cell from the second ring out is then between one and two
corridor widths long at its inner wall. For example, with 6 cells in the
first ring, twelve rings have 1, 6, 12, 12, 24, 24, 24, 24, 48, 48, 48
and 48 cells. This is the adaptive rule for a polar grid in Buck,
*Mazes for Programmers* (2015), chapter 7, kept to doublings. The other
setting doubles **every so many rings**, at each ring whose number is a
multiple of the setting. At 2 it is brickmaze's own rule: 4, 4, 8, 8, 16,
16. The second condition of the first formula applies to either setting,
so a ring is never divided so finely that a player could not pass
between its spokes.

A grid maze of $`N`$ rings is $`2N - 1`$ cells each way, the room being
the cell in the middle. Its cells are $`\text{round}(R / (N - \tfrac{1}{2}))`$
apart, a whole number, so that every wall lies on the lattice.

#### Taking the walls out

Every wall starts standing. A walk begins in the cell inside the way in.
At each step it moves into a cell it has not visited, chosen at random
among those beside it, and takes out the wall it passes through. When no
such cell is beside it, it goes back one step along the way it came. It
ends when it is back at the start with nothing left to visit
(`carve` in `maze.rs`). This is the randomised depth-first search, often
called the recursive backtracker, kept on a list and not on the call
stack so that a large maze cannot overrun the stack.

Every cell is entered once, through one wall, so the gaps are a spanning
tree of the cells. A tree gives the two properties a maze needs: every
cell can be reached, and between any two cells there is exactly one way,
so the maze has one solution and no loops. Any spanning tree gives those.
The walk was chosen for the shape of its tree. It goes on as far as it
can before it turns back, so corridors are long and winding and few
branches leave them.

The alternative weighed was a tree grown from anywhere on its edge, which
is Prim's method with random weights, and is close to what Kruskal's
method and Wilson's uniform tree give. Those have many short dead ends
(Buck, "Maze Generation: Algorithm Recap", 2011). The test
`corridors_are_long_and_dead_ends_few` measures both on the same cells,
over twelve mazes of nine rings of each kind:

| | Dead ends, the walk | Dead ends, grown from anywhere | Way through, the walk | Way through, grown from anywhere |
|---|---|---|---|---|
| Theta, 157 cells | 11.4% of cells | 33.2% | 84 cells | 12 |
| Grid, 289 cells | 11.0% | 32.1% | 120 cells | 13 |

The way through the walk's maze visits about half its cells, so it
cannot be found by heading for the middle.

The room is left out of the walk and given one door afterwards. Walked
into like any other cell, the room of a theta maze has every cell of the
first ring beside it, and the walk would leave it by several of them, so
corridors would run through the goal. Its door is put in the cell beside
it that is furthest from the way in along the corridors, which makes the
way through as long as that maze allows.

The numbers come from the seed by the generator the patterns use
(SplitMix64), so one seed and one set of settings is always one maze.

#### The walls as one outline

The outline fitter asks one thing of a form: how far a place is from its
surface, negative inside. For a maze that is the distance to the nearest
wall (`Layout::wall`), and each wall near a place is found by
arithmetic. With $`r`$ the place's distance from the middle and
$`\theta`$ its angle, the nearest ring wall is wall
$`j = \text{round}(r / g)`$, and its arc there is the one numbered
$`\lfloor \theta\, n / 2\pi \rfloor`$ of that wall's $`n`$. Inside a
standing arc the distance is

```math
d = \left| r - j g \right| - \tfrac{t}{2}
```

and an arc whose neighbour has been taken out also ends there, on the
line from the middle through the spoke's place. The nearest spoke is at
the angle $`\text{round}(\theta\, n_k / 2\pi) \cdot 2\pi / n_k`$, and is a
rectangle $`t`$ wide from $`k g - t/2`$ to $`(k + 1) g + t/2`$ out from
the middle. It runs half a thickness past each ring wall so that it
closes against the wall's far face. The distance to the maze is the least
of these, so a spoke and the ring wall it meets are one solid and are
fitted with no seam.

The alternative was each wall as a polyline in a search grid, as a
spline's band is. That would have made every circle a chain of chords
and every wall a solid of its own, rounded where it met the next.

The middle of a wall is put on a lattice line if the wall is an even
number of cells thick and down the middle of a row of cells if it is
odd, as a band's is (7.2). The spokes that lie along the axes, and every
wall of a grid maze, are then whole cells. A grid maze has no
discrepancy at all.

#### Fitting a square at a time

The walls are fitted in squares of ground 96 cells each way, every square
as an outline of its own, and the pieces are put together in the squares'
order (`Walls::fitted`).

Fitted as one outline they took too long. The fitter searches each
stretch of an outline for its corners, and a maze's walls are one outline
or a few, a hundred times as long as a ring's and joined at every spoke.
Its time rose faster than the length: a maze of 12 rings took 1.3
seconds and one of 13 took 10.8. In squares no outline is longer than a
square holds, so the time goes by the area. A maze of 16 rings took 17.7
seconds as one outline and takes 1.4 in squares, on one thread.

The squares are also the work shared out over threads (see
[Threads](performance.md#threads) in performance.md). A square does not depend on
any other, each is given to whichever thread is free, and the results are
taken in the squares' order, so a maze is the same bricks in the same
order on one thread or sixteen. The test
`a_maze_is_the_same_bricks_on_any_number_of_threads` holds it to that.

A cut between two squares is along lattice lines, so it is exact: the
pieces either side are whole cells there, with no gap and no overlap. It
costs bricks, because a sloped brick cannot cross a cut. Measured on the
maze of 16 rings, the squares lay 4% more pieces than one outline and
leave 3.5% of the walls' area amiss against 3.4%. Squares of 64 and 192
cells were slower (2.1 and 2.5 seconds).

The squares are set out from the middle of the maze, half a square to
each side of it, so no cut runs along the spokes on the axes. For a grid
maze a square is an even number of the maze's cells across, which puts
every cut down the middle of a row of cells and never along a wall.

#### Textures on the walls

<img src="images/maze-bricks.png" width="340" alt="A theta maze with brick walls seen from a low angle: courses of red brick with pale mortar run level round every ring wall, with upright joints on the straight spokes and the wall tops"> <img src="images/maze-hedge.png" width="340" alt="A theta maze whose walls are clipped green hedge, on a brown floor, with a yellow strip along the corridors">

**Texture** sets what the walls are made of. Plain walls are the fit as
it stands. Planks, bricks, cobblestone and medallions are the tile
patterns of 7.9, and on a maze they are wrapped along each wall and not
pushed down through the whole maze from above, which would show a
brick's face on the wall tops and stripes on every wall
(`Walls::patterned`).

The pattern is drawn once, flat, by the code that draws it on a floor
(`lay_mosaic_on`), on a sheet as long as all the walls unrolled end to
end and as tall as they stand. Each ring wall is unrolled from the x axis
round, one cell of the sheet to one cell of the wall's middle circle. A
place in a wall at angle $`\theta`$ in ring wall $`j`$ is at
$`\lfloor \theta\, j g \rfloor`$ along that wall's part of the sheet, so
every place on one line through the wall towards the middle has the same
column of the sheet behind it. A spoke is unrolled outwards from its
inner end. Each wall has a part of the sheet to itself, so no two walls
show the same bricks.

Every piece of the fit is then a column from the ground up, and each
cell of its height takes the sheet's colour at that height. A block is
taken one cell of ground at a time, so a joint between two bricks is one
cell wide and goes through the wall. Cells of one colour are joined into
bricks again. Because every piece is cut at the same heights, the line
between two courses of bricks is level and unbroken round a whole ring.

A texture colours the walls and never moves them, as on any form (see
[The edge](#the-edge-the-forms-own)). The fit is not changed: each piece
keeps its outline and is only cut across its height. The curved face of
a ring wall is long sloped bricks, and a sloped brick is one colour to a
course, the colour where the middle of its solid half lies. So on a
curved face the upright joints fall where one sloped brick ends and the
next begins, and cobblestones there are blocks as long as the sloped
bricks. A sloped brick whose middle lies on a joint takes the colour of
the brick beside the joint; without that, one in nine was a slab of
mortar a dozen cells long. The straight spokes along the axes, the wall
tops and all of a grid maze are whole cells and carry the pattern
exactly. Shortening the sloped bricks to a brick's length would carry it
everywhere and would fit the curve less closely, which is the choice
7.9 made the same way for a floor's edge.

A rug is not wrapped. It is one figure with a middle and a border, and
cut into the strips of a hundred walls it is none, so a maze given a rug
has plain walls. Bevel and border do nothing on a wall. The pass that
patterns the sides of a box (7.9) is not run on a maze: it takes a form's
outermost layer of whole cells, and it patterned over the outside of a
grid maze before it was kept off.

**Hedge** is not a pattern. The walls are not fitted at all. The hedge
of the Plant form (7.10) is grown along the line of every wall: each run
of arcs standing side by side is one line, and each spoke is one. All of
them are one plant (`Model::laid_all` in
[core/src/tree.rs](../core/src/tree.rs)), so where two walls meet the
hedges run into each other and no brick is laid twice. That function is
the only thing the maze asks of the plants' code. A hedge wall is at
least 6 cells thick and 12 tall, the least a hedge can be.

#### The floor, the way through and the colours

A floor, if asked for, is the disc or the square out to the outside face
of the rim, fitted as an outline and laid under the walls, which then
stand on it. The way through is a strip one cell high on the ground, a
quarter as wide as the narrowest gap it passes. It runs along the middle
of each corridor and crosses from one ring to the next along a line
towards the middle of the maze, through the middle of the outer of the
two cells, which is inside the gap the two share.

A hedge maze's footpath is a path of separate stepping stones laid by
the same code as stones on any flat form (`pattern::lay_stones`), one
layer a cell thick in the layer the hedges stand in, on the floor if
there is one. The hedge is fitted first. Every cell any of its bricks
stands over, at any height, is its footprint, and the stones' region is
the ground inside the rim's outer face and outside every wall that is
at least 3 cells from the footprint. The distance is found once for
every corner of the grid, by a chamfer distance transform (two sweeps,
a step along a row 1 and across a diagonal $`\sqrt 2`$), and between
corners as the four make it. The stones' middles are about 9 cells
apart, with a gap of 3 between stones, which gives stones of about 22
cells, five across, and their edges 4.5 cells from the footprint. The
corridors of the usual maze are 16 to 18 cells wide between footprints,
so they take one stone across or two side by side. Until 2026-11-18 the
stones were laid edge to edge over the whole corridor, to the hedges'
foot; the user judged them too close together and hugging the edges. A
brick that still reaches within two cells of the footprint, along a row,
a column or a diagonal, is cut down to the cells it has clear if it is
a block and left out if it is sloped.

The way through, when it is marked, is the stones the strip crosses or
comes within a gap of, in the strip's colour, and no strip is laid: a
strip running on across the ground between the stones would read as a
second path. A stone's bricks are known by the stone whose middle is
nearest them. Taking only the stones the strip crossed left the trail of
a grid maze in four pieces, where the strip ran down the gap between two
stones side by side.

A test holds the path to what the user asked for: no stone within two
cells of the footprint; at least one clear cell between two stones; every
cell of the corridors within seven cells of a stone; and the stones one
group when those within five cells of each other are joined, so the path
runs on through the way in, every corridor and the room. Its marked
stones are one group by the same rule.

A maze's bricks carry colour numbers, as a pattern's do. With plain
walls there are three: the floor, the walls and the strip. With a
texture or hedge there are eight: the first is the floor and also the
mortar or the hedge's stems, the last is the strip, and the texture's
own numbers are between. A pattern's seventh feature shares the first
feature's colour, which leaves the last number free for the strip. A
footpath's stones take numbers 8 to 15, after the hedge's, so a hedge
maze's colours are sixteen.

#### What is refused

Every setting is brought within its range before anything is laid out:
2 to 40 rings, 1 to 64 cells in the first ring. Three sizes are then
refused with a message that says what to change, each before the work it
would cost:

| Limit | Why |
|---|---|
| walls 40,000 cells long in all | four or five seconds of fitting on one thread |
| a textured maze whose walls unroll to 1,500,000 tiles | each tile is drawn by the pattern's rule, up to 4 microseconds for cobblestone |
| hedge of 1,000,000 cells cubed (length by thickness by height) | a hedge is 0.1 to 0.25 bricks to each cell of that volume, so this is 100,000 to 250,000 bricks and about eight seconds on one thread |

#### What is measured

Walls 30 tall and 4 thick (hedge 6), on a desktop with 16 logical cores,
the least of three builds
(`cargo run --release -p brickloft-core --example timing -- maze`):

| Maze | Walls | Bricks | One thread | 16 threads |
|---|---|---|---|---|
| Theta, 4 rings, radius 80 | plain | 514 | 81 ms | 26 ms |
| Theta, 4 rings, radius 80 | bricks | 11,997 | 0.11 s | 42 ms |
| Theta, 4 rings, radius 80 | cobblestone | 8,675 | 0.26 s | 62 ms |
| Theta, 4 rings, radius 80 | hedge | 27,125 | 1.1 s | 0.23 s |
| Theta, 6 rings, radius 120 | plain | 1,122 | 0.18 s | 40 ms |
| Theta, 6 rings, radius 120 | bricks | 25,045 | 0.25 s | 75 ms |
| Theta, 6 rings, radius 120 | cobblestone | 18,898 | 0.59 s | 0.13 s |
| Theta, 6 rings, radius 120 | hedge | 54,903 | 2.5 s | 1.0 s |
| Theta, 9 rings, radius 180 | plain | 2,415 | 0.73 s | 0.15 s |
| Theta, 9 rings, radius 180 | bricks | 52,694 | 0.77 s | 0.19 s |
| Theta, 9 rings, radius 180 | cobblestone | 37,155 | 2.2 s | 0.33 s |
| Theta, 9 rings, radius 180 | hedge | 118,989 | 5.7 s | 1.9 s |
| Theta, 16 rings, radius 320 | plain | 6,870 | 2.3 s | 0.34 s |
| Theta, 16 rings, radius 320 | bricks | 149,553 | 2.6 s | 0.85 s |
| Theta, 16 rings, radius 320 | cobblestone | 104,728 | 6.4 s | 1.6 s |
| Theta, 16 rings, radius 320 | hedge | refused: too much hedge | | |
| Grid, 6 rings, radius 120 | plain | 97 | 0.13 s | 74 ms |
| Grid, 6 rings, radius 120 | bricks | 10,582 | 0.46 s | 0.56 s |
| Grid, 6 rings, radius 120 | cobblestone | 16,827 | 0.84 s | 0.17 s |
| Grid, 6 rings, radius 120 | hedge | 60,009 | 3.1 s | 0.71 s |

The desktop was running other builds when these were taken, so the
figures for sixteen threads are higher than an idle machine gives, by
an amount that differs from row to row.

A maze is built at brick size 1, and a maze too large in cells is
refused, not stepped up to larger bricks as other forms are (section 9).
Its walls are a few cells thick and its corridors are sized to be
walked, so at a coarser size it would be a different maze. Fewer bricks
come from fewer rings. The one exception is a hedge maze refused as more
hedge than may be built, which is built at the finest larger size that
is not, since a hedge has no exact thickness to lose.

#### Where it falls short

- A texture on a curved face is as coarse as the sloped bricks there, as
  described above. A grid maze has none of this.
- A textured maze is tens of thousands of bricks, because every course
  and every line of mortar is its own layer of bricks.
- The hedge keeps the Plant form's foot: the lowest tenth of its height
  is stems with air between, and a hedge has 40 plants at most, shared
  among the walls by length, so a long wall has few stems under it.
- A cut between two squares can fall along a ring wall where the wall is
  tangent to it, which lays that stretch as two thinner runs of bricks.
- The room is one ring across and cannot be made larger, and there is
  one way in. A maze cannot be mirrored.

### 7.12 Furniture

Furniture is the one form whose bricks are worked out directly from its
size and settings, with no solid to fit them to
([core/src/furniture.rs](../core/src/furniture.rs)). The first kind was
a bookcase, and the method is explained on it. It is boards and books, and each of those is a box on the
lattice, so each can be written down as a brick as soon as its place is
known. The build is therefore exact at every size. A wall of bookcases 400
microbricks wide and 240 tall is 3,877 bricks and is laid in about
0.3 ms.

<img src="images/furniture-bookcase.png" width="330" alt="A bookcase in bricks: an oak carcass with a cornice and a skirting, four openings, and books of several colours standing in runs, with a pile lying flat and one book leaning"> <img src="images/furniture-walnut.png" width="330" alt="A wider bookcase in dark wood, divided by an upright into two bays, with books in dark reds, greens and tans">

The cell-by-cell fitter of section 7.1 could have built a bookcase from a
distance function, as it builds a tree. It was not used, because that
fitter joins neighbouring cells into the largest boxes it can. Two books of
one height standing side by side would become one brick, and a shelf would
be joined to the side that carries it. A book has to be a brick of its own
to have a colour of its own.

#### The carcass

The form gives a box, kept as a cube's is (section 7.2): a width, a depth
and a height in whole microbricks. The carcass is built inside that box the
way a joiner builds one. Two sides stand on the floor for the whole height,
and the top lies over them. The bottom board sits between the sides, on the
floor or lifted on a kick board that is set one microbrick back from the
front. A back panel one microbrick thick closes it behind. Each board is
one brick, unless it is longer than the longest brick allowed, in which
case it is cut into as few lengths as that allows.

The number of shelves follows from the height. Write $`t`$ for the
thickness of a board, $`H`$ for the height inside (from the top of the
bottom board to the underside of the top) and $`s`$ for the clear spacing
asked for. The number of openings is

```math
n = \mathrm{round}\left(\frac{H + t}{s + t}\right)
```

In words: an opening and the shelf above it take $`s + t`$ microbricks,
and the height has room for about $`n`$ of them once the top board is
counted as the last shelf. The count is kept to at least 1, and to no more
than leaves every opening 2 microbricks clear. The $`H - (n - 1)\,t`$
microbricks of clear height are then shared equally among the openings.
Any left over go one each to the lowest openings, where tall books are
kept. For example, the usual bookcase is 60 tall with boards of 2 and a
plinth of 3, so $`H = 60 - 3 - 2 - 2 = 53`$. With $`s = 11`$ that gives
$`n = \mathrm{round}(55 / 13) = 4`$ openings and 3 shelves, and the 47
clear microbricks are shared as 12, 12, 12 and 11.

The uprights follow from the width in the same way. With $`W`$ for the
width inside and $`b`$ for the widest bay allowed, the bookcase has the
fewest bays that are no wider than $`b`$:

```math
m = \left\lceil \frac{W + t}{b + t} \right\rceil
```

The bays are equal to within a microbrick, and a bay that is one wider is
put in the middle, where it looks intended. Each upright runs the whole
height inside and the shelves run between the uprights, so every shelf of
every bay is one board. A bookcase dragged taller therefore gains a shelf
each time there is room for one, and between those heights its openings
grow one microbrick at a time.

Two limits keep the proportions of a small bookcase. A board is no thicker
than a twelfth of the width or the height, and a plinth no taller than an
eighth of the height. Without them, a bookcase set up at 60 tall and
dragged down to 20 kept boards of 2, and half its height was wood. A box
under 3 microbricks wide or tall is built as one block, so that a side
dragged all the way in still builds something.

#### Mouldings

**Cornice and skirting** adds a chamfer under an overhanging top and
another round the foot, on the front and both sides. Each is a ramp laid
along the side, with a hip (a quarter of a square pyramid) at each front
corner. The two strips therefore meet at the corner in a mitre, with no
step. The mouldings stand out from the carcass by half a board, 3
microbricks at most, and the carcass is set in by the same amount, so the
form's size is the size of the whole piece. A curved profile such as an
ogee was not attempted. The sloped bricks are flat from corner to corner
of their box, and a curve stepped out of single cells would be rougher
than the chamfer. Where sloped bricks are turned off, the mouldings are
square bands.

#### Books

Each opening is filled from a run of random numbers of its own, seeded by
the form's seed, the number of its bay and the number of its shelf from
the bottom. One run for the whole bookcase would make every book after a
change depend on that change, so dragging the top up by one microbrick
would rearrange every shelf below. With a run for each opening, a shelf
that keeps its size keeps its books while the bookcase is resized.

**Books** sets how many microbricks of each shelf's width have something
standing on them, varied by a fifth either way from shelf to shelf. Those
microbricks are laid as one run of upright books against the left side of
the bay, or one against the right, or one at each end. The room left over
is then in one place, as it is when books are taken out and the rest are
pushed along. Within a run, each book takes the height of the one before
it, give or take a microbrick, and a new height begins one time in four,
so the books stand in sets.

A book's sizes come from its opening. It is as tall as the clear height
less one microbrick, down to a little over half of that. It is 1 to 3
microbricks thick, depending on the spacing, and thin books are the most
common. It is as deep as the shelf less one microbrick, down to two thirds
of that, and it is pushed to the back, so the spines stand at different
depths.

<img src="images/furniture-library.png" width="700" alt="A wall of bookcases in bricks, six bays wide and six openings tall: runs of books against the uprights with gaps between them, piles of books lying flat, leaning books and a few ornaments">

A wall six bays wide. The shelves are about two thirds full.

Some shelves also hold a book leaning on the end of a run, a pile of two
to four books lying flat, or an ornament (a vase, a box or a picture
frame). Their widths are taken out of the run. Added on top of it, as they
first were, they made a shelf that was asked to be a fifth full two fifths
full. A lying book is never longer or deeper than the one under it, and a
leaning book is never taller than the book it leans on.

A leaning book is a sheared box: a ramp under the face that overhangs, a
box, and a ramp over the face that has leant away. That is three bricks,
or two when the book leans as far as it is thick. A box turned to the true
angle would have its corners off the lattice.

No brick is tested against another after it is placed. Every book is given
its own stretch of the shelf's width, and stands on the shelf or on the
book under it. The tests in
[core/src/furniture/tests.rs](../core/src/furniture/tests.rs) check the
result instead: no two bricks share room, every book has a brick under
each cell of its foot, and every book lies inside its opening.

#### Colours and limits

The bricks carry eight colour numbers: 0 for the wood, 1 for the back
panel, and 2 to 7 for the books and ornaments. A book never takes the
number of a book it touches at its side, because two neighbours of one
colour read as one thick book.

A form may be 2,000 microbricks each way, which at the closest spacing
would be 400,000 openings. A bookcase of more than 12,000 openings, or
with room for more than 60,000 books, is refused before anything is laid,
and the message names what to change. The largest bookcase the dots can
drag out, 800 wide and 800 tall, is 25,819 bricks and is laid in
about 2 ms. Furniture is always built at brick size 1 (section 9). Its
boards are whole microbricks thick, and on a coarser grid a
board 2 thick would become 3 thick or vanish.

#### The other kinds, and what they share

A bookcase was the first kind. There are twenty-six more: cupboards,
tables, seating, lights, a bed, plants in pots and pictures.
Each is a function from the box and the settings to bricks, in a file of
its own under [core/src/furniture/](../core/src/furniture/), and each is
laid out directly as the bookcase is. Only a plant growing in a pot is
fitted (see below).

<img src="images/furniture-set.png" width="700" alt="One seed's set: a dining table, two chairs, a bench, a low cupboard, a standard lamp, a coffee table with a glass top and a sofa, all in one set of colours">

A table, its chairs, a bench, a cupboard, a lamp, a coffee table and a sofa of one seed.

The kinds are built from a few shared parts
([parts.rs](../core/src/furniture/parts.rs)). A round top is an octagon:
three boxes and a sloped brick at each corner, seven bricks at any size.
The outline fitter of section 7.2 would give a rounder edge. It was not
used, because it is a fit to be run and measured for every top, and
furniture is laid without one. A tapered leg keeps its outer corner upright and
narrows on its two inner faces, by a ramp on each and a hip between them.
A turned leg is square blocks of two widths: a foot, a ball, a shaft, a
collar, a neck and a head. A lampshade or a tall planter is a ring of
four ramps and four hips round a core. A door or a drawer front stands
one microbrick in front of a cupboard's body with a microbrick left
between it and the next, which is the dark line between two doors. The
body itself is one solid block, because nothing inside a closed cupboard
can be seen.

No kind refuses a small size. Below the least size at which it has
parts (three to six microbricks, by kind) a piece is one block, as a
bookcase is.

#### Seeds and sets

A piece's seed picks every choice its own settings leave on Random
([kinds.rs](../core/src/furniture/kinds.rs)): which leg, which
chair back, which handle, which lampshade, how heavy the sections are,
wood or a thin metal frame. It picks without knowing the kind. The
function that turns a seed into choices, `Set::of`, is given no kind and
draws one number to each choice in a fixed order, so a dining table and a
chair of one seed are given the same legs, the same weight and the same
wood. (A chair at its usual size has legs one microbrick thick, too thin
to be turned or tapered, and there they are square.) Had each kind drawn
its own numbers from the seed, a table and its chairs would have matched
only by chance. A kind's own setting (a table's legs, a chair's back)
overrules the seed for that piece alone.

There were once five named styles, each a list of choices that went
together, and the seed chose within one. They were taken out at the
user's request. One rule of theirs stays, because without it the pieces
look wrong: a metal frame is thin and plain, with square legs and no
planks or cornice, and its top is a slab.

Colour numbers follow the same idea. For every kind but the bookcase, the
plants and the pictures, a number names what a thing is made of: 0 the
wood, 1 a second wood or the paint of doors, 2 metal, 3 upholstery, 4 a
second cloth, 5 the light of a lamp, 6 pale linen, 7 a top of another
stuff. A table's top and a cupboard's door are therefore the same wood in
the same number, and one set of colours paints a whole room.

#### Lights and metal in the game

A lamp's bulb and a candle's flame are bricks of colour 5. In the file
the editor copies ([editor/src/brz.rs](../editor/src/brz.rs)) each is
written in the game's glowing material, and the bricks a piece names as
its lights also carry a point light, as the lights of a dressed pine do.
A lamp names one brick, however many bricks of it glow, and a chandelier
one for each of 8, 16 or 24 of its flames by its size, spread evenly
over them (`MOST_LIGHTS`, 24 to a piece). Bricks of colour 2 are written
in the game's metal, and a chandelier's glass in the game's glass, which
a player walks through. The piece is built again when the file is written, turned
and flipped as it stands, and each brick is looked up by where it is, so
a lamp laid on its side is still lit.

#### Pieces drawn as cells

The chandeliers, the four-poster bed, the Tiffany lamp and the staircase
(phase 8) have curves, wedges and shells, which boxes laid one at a time
would make a box to a cell and would have to keep apart by hand. They
are drawn as cells, each of one colour, in a hash map keyed by position
([cells.rs](../core/src/furniture/cells.rs)): a part drawn over another
keeps the first part's cells. At the end the cells of each colour are
joined into boxes greedily, along x, then those rows along y, then those
slabs up, each no longer than a brick may be (the pass of
`fit_volume::merge`). A pole or a light is kept apart, its cells claimed
so that nothing else is drawn in them, and laid after the boxes. A piece
that would draw more than six million cells is refused.

A curve is drawn as a stroke: a cube of its thickness at each point,
centred on the point, with cells enough between one cube and the next
that they meet face to face, so that the piece is one piece by the test
of what floats. Angles are turned by a Taylor polynomial and measured
by an arctangent series, both of additions, multiplications and
divisions only, so that a build is the same on every machine.

**Chandeliers.** Drawn in the largest square of the plan. Where arms come
in fours, one quarter is drawn and its cells turned a quarter three
times about the square's middle, so the chandelier is the same from
every side. An arm is a cubic Bézier in the plane through the axis, from
the plate $`(r_0, z_0)`$ through $`(r_0 + 0.6\ell, z_0 - d)`$ and
$`(r_1, z_0 - d)`$ to the nozzle $`(r_1, z_0 + \text{rise})`$, its dip
$`d`$ kept within the box. Festoons and bags sag as parabolas. The
designs, the counts by size and the lights are in
[furniture.md](plan/furniture.md) Part 4.

**Four-poster bed.** The plain bed is laid in the box between the posts,
and the rest is drawn round it, kept out of the bed's box. A post is
stacked rounds of its profile's radius at each height; curtains are
pleats of columns set back a cell in turn, a quarter of the bay wide
above the tie and flaring to a half at the floor.

**Tiffany lamp.** The shade is the shell of a solid of revolution: the
cells inside the profile with a cell outside beside, above, or at a
corner of either. A cell's place on the shade unrolled is its angle and
its arc length down the section, summed layer by layer; the glazing's
rule gives it a piece and a colour, and a glass cell beside a cell of
another piece, on the side of the higher-numbered one, is foil. The
glass colours carry an alpha and are written as the game's glass.

**Staircase.** A flight's rise is shared among its risers as evenly as
whole cells allow and its run among its treads; a tread is a riser and a
cell thick, so that each meets the next face to face. A spiral's tread is
every cell of the ring round its post whose angle lies in the tread's
turn, the turn being the tread's depth on the walking line two thirds of
the way out, divided by that radius. See [furniture.md](plan/furniture.md)
Part 9.

#### Plants in pots

A potted plant, a hanging basket and a window box are a container with a
plant in it ([pots.rs](../core/src/furniture/pots.rs)). The container is
laid by rule and is exact: a round pot is stacked octagons with a rim and
a saucer. The plant is one of the Plant form's own (section 7.10),
reached through the functions that form already offers, and it is fitted
cell by cell as any plant is. It is the one part of any furniture with a
discrepancy.

The plant keeps its own proportions. It is grown at the height the box
has room for above the soil, with its spread in the proportion its kind
starts at, and grown again smaller until its flowers are within the
container's footprint (the pot, the basket's bowl, or its own length of a
window box's trough) and the whole of it within 2 cells past that. A
plant with no flowers, a box ball or a palm, is sized by all of it. Once
is not always enough, because a stem's least thickness and a plant's
least height of 12 do not shrink with it; and where growing smaller no
longer brings it nearer (a clump's flowers stand a head apart however
small they are), it is grown with fewer, as many as its share of the room
has place for. What still reaches past is cut off 2 cells past the
footprint, so a leaf may hang over the rim and a flower may not stand
beside the pot. Until 2026-11-19 the plant had the piece's whole box,
which is wider than the pot (a pot is six tenths of the box, a trough
seven tenths of its depth), and tulips and daffodils stood out past their
pots. Built as the small flowers are (section 7.10) was tried and not
kept: in a pot their two-cell heads on one-cell stems were sticks with a
dot on each.
Stretched to fill the box instead, a tulip in a wide pot had a cup as
wide as the pot. The plant gives way to the pot: its distance function is
cut by the box of every brick of the pot, so no brick of the plant shares
room with one of the pot's.

<img src="images/furniture-pots.png" width="700" alt="Eleven potted plants in terracotta, glazed, square and tall pots, one of each plant">

A potted plant is 200 to 600 bricks at its usual size and takes
about 30 ms (a window box of four plants about 0.3 s), where a table takes a few thousandths of a millisecond. A
plant is grown no taller than 120 microbricks however tall the box is.

#### A trellis

A trellis in a planter is exact all through
([trellis.rs](../core/src/furniture/trellis.rs)). The lattice is two
layers, as a joiner nails one: uprights against the wall and rails across
in front of them. A diamond lattice is laths at 45 degrees, each a ramp
and its opposite in every cell it crosses, which is a lath's true width;
stepped out of whole cells it was a stair. An arched top is a square
lattice whose uprights shorten towards the sides.

The climber is laid by rule too, and does not use the Plant form. That
form has no climber, and its nearest thing, a hedge laid along lines, is a
mass of leaf several microbricks thick: along slats one microbrick wide
it buried them. Here a stem goes up an upright, now and then turns along
a rail to the next upright, and stops at a height that **Coverage** sets.
Leaves are single bricks one or two microbricks long, set beside a stem's
cells or in front of them, thickly near the soil and thinly at the stem's
end. A clematis has flowers of one colour among them, a rose of two, and
wisteria has trusses hanging from its stems. Every cell is taken once,
and every leaf is against a stem or another leaf.

<img src="images/furniture-trellis.png" width="700" alt="Six trellises seen from the front, from bare to overgrown, with square, diamond and arched lattices and ivy, clematis, roses and wisteria">

#### Pictures

A framed painting or portrait is a frame and a mosaic one microbrick deep
([pictures.rs](../core/src/furniture/pictures.rs)). The picture is drawn
a microbrick to a pixel by a function of the seed, cut into runs of one
colour row by row, and the runs are joined into the largest bricks by the
code that joins a mosaic's tiles (`pattern::joined`). A sunset 46 by 34,
which is 1,564 pixels, is about 150 bricks.

Every shape in a picture is decided with additions, multiplications,
comparisons and square roots, each of which gives the same answer to the
last bit on any machine. A sine does not, so hills are triangle waves,
and a sky grades by a square. The same seed is therefore the same picture
everywhere.

A painting is a sunset over water, a landscape of four ranges of hills
with firs, or an abstract of divided rectangles, bands or arcs. A
portrait is a cartoon head and shoulders. Everything in it is placed in
whole microbricks by how far a cell is to either side of the middle line,
so a face is its own mirror image exactly, which is most of what makes a
few dozen pixels read as a face. The mouth always turns up at its ends:
at this size a straight mouth reads as displeased. A picture uses up to
29 colour numbers, and one set of colours holds four skins, five colours
of hair and four of clothes, among which the seed picks.

<img src="images/furniture-portraits.png" width="700" alt="Ten framed cartoon portraits in two rows, each a different smiling sitter"> <img src="images/furniture-paintings.png" width="700" alt="Twelve framed paintings in three rows: sunsets over water, landscapes of hills and firs, and abstracts">

### 7.13 Meshes made by other programs

A triangle mesh from a file is the one form here that arrives with no
formula. This section records how fitting one was chosen, with the
measurements, because the first idea for it was the wrong one. The
editor's Imported form builds a mesh by the last of the four routes
described here, and what the form adds round the fitting comes after the
measurements. The code is [`core/src/mesh.rs`](../core/src/mesh.rs) and
the files under [`core/src/mesh/`](../core/src/mesh/). The readers of
mesh files are in [`editor/src/import/`](../editor/src/import/), since
the core library takes a mesh as numbers and knows nothing of files.

#### What must not be lost

Most programs that turn a mesh into toy bricks first fill a grid of
cells and then join the cells into bricks. Testuz, Schwartzburg and Pauly
(2013, [doi:10.2312/conf/EG2013/short/081-084](https://doi.org/10.2312/conf/EG2013/short/081-084))
describe that order: voxelise, merge voxels into larger bricks, repair
what would not hold together. Luo and others (2015, "Legolization",
[doi:10.1145/2816795.2818091](https://doi.org/10.1145/2816795.2818091))
work on which layout of bricks is strong enough to stand, which matters
for plastic and not here, since a brick in the game does not fall. Both
were read in their abstracts only. For bricks that are all boxes the
order is harmless, because a box can show nothing a filled cell cannot.
Brickadia's wedges stretch to any whole-number rise and run, so here the
grid throws away the one thing those wedges are for: a filled cell does
not say which way the surface through it faced, and a roof becomes
stairs that no later step can turn back into a roof.

Zhou, Chen and Xu (2019, [doi:10.1111/cgf.13603](https://doi.org/10.1111/cgf.13603))
are the exception among the papers looked at. Their abstract says the
system keeps an architectural model's repeats, details and planarity,
deforms the mesh so that it agrees with where bricks can stand, and uses
sloping bricks as well as boxes. Only the abstract could be opened, so
what is taken from it is the aim and not a method.

The rule adopted is that the mesh stays in hand until the last brick is
chosen. Every sample that decides a brick is answered by the triangles,
and the direction of a sloped brick comes from the triangle it lies on.

#### The four routes tried

| Route | What it does |
|---|---|
| Blocks | Cubes alone, joined into boxes: what fill-then-join gives. The baseline. |
| Plain | The mesh as a distance function (nearest triangle, signed by the winding number) given to the fitter of section 7.1 unchanged: the best unit piece for each cell, then ramps stretched one way, one cell high. |
| Guided | The same unit pieces. Then each cell the surface crosses is offered the stretched pieces whose sloped face lies the way the nearest triangle faces, to within 3 degrees: a ramp of any whole rise and run up to 12 where the surface runs along an axis, a stretched tetrahedron or cut cube up to 6 each way where it slopes along all three. A piece is laid if it disagrees with the mesh no more than the unit pieces it replaces. |
| Scanned | Guided, with the cells and their samples found from the triangles directly and not by asking a distance function (below). |

Two other approaches were considered and not built at first. Cutting
the mesh into near-flat regions first (growing regions over neighbouring
triangles by their normals, or the variational shape approximation of
Cohen-Steiner, Alliez and Desbrun 2004,
[doi:10.1145/1015706.1015817](https://doi.org/10.1145/1015706.1015817))
would give each region one plane, and so one size of piece and one
lattice for the whole of it. The guided route reaches the same result
for flat faces drawn clean without the regions, by ranking whole layouts
(below). Regions do two things it cannot: they move a large plane onto
the lattice, and they give a face drawn rough one plane. They were built
later as a third fitter (see "Flat faces found whole" below). Laying a
curved region out as one patch, as the sphere and the spun profile are
laid out (sections 7.3 and 7.6), needs the region to be a known kind of
surface, and a mesh's curved parts are not.

#### Layouts, not single pieces

Stretched pieces of one size facing one way tile a flat face if they all
stand on one lattice of boxes. Taken one at a time by what each saves,
pieces from different lattices landed on the same face and blocked each
other, and a flat facet came out as scattered pieces with unit ones
between. So the pieces found are grouped by size, direction and lattice,
the groups are ranked by what all their pieces save and cover together,
and a whole group is laid before the next is looked at. On the gem at
size 77 that took 1,142 bricks to 1,030 and the steps for each cell of
surface from 0.028 to 0.022, and the house at size 56 went from 18
bricks to 10. On curved meshes it is neither better nor worse on
balance: the sphere at 96 lost 16% of its bricks and a quarter of its
closeness, and the torus gained 5% in bricks.

#### Where the time goes, and the scanned route

The plain and guided routes ask the distance function at every corner of
every block of cells near the surface and at 64 places in every cell the
surface may cross. For a mesh each question is two searches of a
hierarchy of boxes: one for the nearest triangle and one for the winding
number. A house of 22 triangles, 56 cells long, took 2.7 to 4 seconds on
one thread, and a sphere 96 across took 85 to 165 seconds. That is well
tuned code doing work it need not do.

The scanned route gets the same answers from the triangles:

1. A cell is crossed by the surface exactly when a triangle overlaps its
   box, so each triangle is laid into the cells it overlaps (the
   separating-axis test of Akenine-Möller 2001,
   [doi:10.1080/10867651.2001.10487535](https://doi.org/10.1080/10867651.2001.10487535)).
2. The winding number changes by exactly one across a triangle and
   nowhere else. It is worked out through the hierarchy once for a cell,
   near its middle, and each of the cell's 64 samples and 8 corners is
   that number plus or minus one for every triangle of the cell that the
   line from the middle to the sample passes through.
3. A cell no triangle touches is all inside or all outside, and so is
   the run of such cells between two that are touched: one winding
   number settles a run.

With $`T`$ triangles, $`S`$ cells on the surface and $`V`$ cells in the
box, the plain route makes about $`70 S`$ searches of the hierarchy and
the scanned route about $`2 S`$, with $`72 S`$ tests of a line against
the few triangles of one cell. Nothing is asked of a cell inside the
form: the inside is runs of cubes, written into the one byte a cell that
the fitter of section 7.1 already keeps, which is the only thing whose
size goes by $`V`$.

A test (`scanning_the_triangles_gives_the_bricks_that_asking_the_distance_everywhere_gives`)
holds the two to the same unit piece in every cell of a house, a gem, a
torus and a lumpy ball. They may differ only in a cell with a corner
lying exactly on the surface, which either may count as in or out.

#### What was measured

Bricks are measured from the bricks alone (`mesh::measure::measure`).
Discrepancy is the volume where bricks and mesh disagree, as a share of
the mesh's volume. The gap is how far the outer faces of the bricks
stand from the surface, in microbricks. Steps are the area of faces
between two cells with brick on one side and none on the other where the
mesh is the same on both, for each cell the surface crosses, which is
how the roughness of a seam between joined forms is measured too. The
meshes are made by rule (`mesh::made`): a box turned 20 degrees about
the upright, the same box tilted 25 degrees as well, a sphere of 9,024
triangles, a torus, a gem of eight flat faces that each slope along all
three axes (in whole numbers at size 48), a house with a roof at 1 in 2
(on the lattice at size 56), a lumpy ball with no flat face, and a figure
with a head, a body, arms and legs standing on a disc. The figure is
124,136 triangles drawn as one skin on a grid of 96 cells
(`made::surface_of`), which is how a network that makes a model from a
photograph arrives at its mesh, so it has that kind of mesh's small even
triangles, rounded corners and faintly ribbed flat faces.

| Mesh | Size | Route | Bricks | Discrepancy | Worst gap | Steps per surface cell | Unit sloped bricks |
|---|---|---|---|---|---|---|---|
| Box turned 20° | 96 | Blocks | 79 | 2.97% | 0.54 | 0.306 | 0 |
| | | Plain | 288 | 1.66% | 0.67 | 0.089 | 15 |
| | | Scanned | 182 | 1.81% | 0.67 | 0.097 | 106 |
| Box turned and tilted | 96 | Blocks | 2,265 | 2.91% | 0.50 | 0.418 | 0 |
| | | Plain | 5,722 | 1.12% | 0.82 | 0.076 | 1,056 |
| | | Scanned | 3,545 | 0.90% | 0.82 | 0.051 | 1,715 |
| Gem | 48 | Blocks | 320 | 7.42% | 0.28 | 0.432 | 0 |
| | | Plain | 1,794 | 3.52% | 0.33 | 0.116 | 1,472 |
| | | Scanned | 133 | 0.00% | 0.00 | 0.000 | 0 |
| Gem | 77 | Plain | 5,684 | 2.17% | 0.59 | 0.125 | 3,875 |
| | | Scanned | 1,030 | 0.32% | 0.59 | 0.022 | 390 |
| House | 56 | Blocks | 21 | 1.67% | 0.22 | 0.141 | 0 |
| | | Plain | 40 | 0.00% | 0.00 | 0.000 | 0 |
| | | Scanned | 10 | 0.00% | 0.00 | 0.000 | 0 |
| House | 90 | Plain | 167 | 2.46% | 0.69 | 0.094 | 8 |
| | | Scanned | 65 | 2.75% | 0.69 | 0.110 | 14 |
| Sphere | 96 | Blocks | 3,431 | 1.46% | 0.54 | 0.430 | 0 |
| | | Plain | 16,912 | 0.60% | 0.65 | 0.109 | 9,920 |
| | | Scanned | 7,642 | 0.58% | 0.64 | 0.063 | 3,084 |
| | | The editor's own sphere | 2,426 | 1.13% | 0.70 | 0.019 | 0 |
| Torus | 128 | Plain | 14,854 | 1.07% | 0.64 | 0.108 | 8,088 |
| | | Scanned | 10,287 | 1.14% | 0.68 | 0.090 | 4,365 |
| | | The editor's own torus | 235 | 11.04% | 5.89 | 0.122 | 0 |
| Lumpy ball | 96 | Plain | 15,259 | 1.05% | 0.73 | 0.122 | 9,094 |
| | | Scanned | 10,388 | 0.95% | 1.31 | 0.087 | 4,602 |
| Figure | 100 | Blocks | 1,355 | 4.23% | 0.55 | 0.336 | 0 |
| | | Scanned | 4,462 | 1.81% | 1.73 | 0.078 | 1,805 |

A flat face at a whole-number slope comes out exact: the gem at size 48
is 133 stretched corner pieces lying in its eight faces, and the house
at 56 is ten bricks. A flat face at an awkward slope comes out as the
nearest whole-number pieces in courses, with unit pieces where the
courses slip: the turned box is 182 bricks against 288, with ramps 8 by
3 in runs the height of the wall. On curved meshes the guided pieces
take a third to a half off the brick count and a sixth to two fifths off
the steps, and are about as close.

The editor's own sphere is still three times smoother than a sphere
brought in as a mesh, in a third of the bricks, at twice the
discrepancy: it is laid out as one design, and a mesh's curved surface
is fitted piece by piece. Its own torus is 235 bricks and an octagon in
section, 11% from the round tube.

Times and memory are in [performance.md](performance.md).

#### The Imported form

The editor's Imported form
([`core/src/mesh/form.rs`](../core/src/mesh/form.rs)) builds a mesh by
the scanned route. The steps it adds are numbered here in the order they
run.

1. The mesh is stood in the lattice. Its size is the length of its
   longest side in microbricks, and its point is its foot, the middle of
   the underside of its box, so that making it larger leaves it standing
   on the floor it stood on. The low corner of its box is then moved to
   the nearest lattice plane along each axis. A mesh drawn in whole
   units, built at a size equal to its length in those units, has every
   flat face on a lattice plane wherever it is dragged. That is why the
   house at 56 and the gem at 48 are exact in the table above.
2. The cells the surface crosses are found and sampled, as described
   under the scanned route.
3. Loose pieces are dropped, if the form asks for that. A piece is a set
   of cells that hold brick or that the surface crosses, joined through
   their faces. A piece whose box is shorter than the size asked for
   along every axis is emptied. Pieces are judged as they are built and
   not as they are modelled, because a model's floating scrap is often
   several shells, and a scrap that touches the body by one triangle is
   one mesh with it.
4. The inside is emptied, if a shell is asked for. The wall that stays
   is the cells the surface crosses and the full cells within the
   shell's thickness of them.
5. Stretched pieces are laid along the surface, as described under the
   guided route.
6. Each cell that can be seen is given a colour, if the mesh has
   colours, and what is left is joined into boxes of one colour.

Two of these steps were first written another way and measured wrong.

Pieces were to be found by flooding from cell to cell. A flood keeps a
place in its queue for every cell of the largest piece, which is the
whole inside of the model: 27 million places for a solid 300 across.
Pieces are found a run of cells at a time instead. A run is a stretch of
occupied cells along x, two runs in neighbouring rows that overlap
belong to one piece, and a union-find
([Wikipedia](https://en.wikipedia.org/wiki/Disjoint-set_data_structure))
records which piece each run is part of. A solid has a few runs in each
row, so the same model is some hundreds of thousands of runs.

The shell's wall was first counted in steps through the faces of cells.
Along a diagonal, six such steps reach 3.5 cells deep, so a ball asked
for a wall of 6 had less brick in it than a true wall of 6 has
(21,815 cells against 22,016), and the test of the shell failed on it.
The wall is now counted in steps to any of the 26 cells round a cell. It
is never thinner than was asked and is up to 1.7 times as thick along a
diagonal. Its inner face is stepped, and nobody sees it from outside.

A stretched piece is laid only where it disagrees with the mesh no more
than the unit pieces it replaces (`guided` in
[core/src/mesh/guided.rs](../core/src/mesh/guided.rs)). Until 2026-11-21
**Simplify** could loosen that. It priced a brick in microbricks of
disagreement with the mesh, as it priced a brick of a flat outline in
area, and above 0 a stretched piece could disagree more, by the price
for each brick it saved. It bought bricks at the cost of both closeness
and smoothness, and most of what it could buy was bought by 0.25:

| Mesh | Simplify | Bricks | Discrepancy | Worst gap | Steps per surface cell |
|---|---|---|---|---|---|
| Lumpy ball, 96 | 0 | 10,388 | 0.95% | 1.31 | 0.087 |
| | 0.25 | 6,993 | 1.78% | 1.95 | 0.102 |
| | 0.5 | 6,746 | 2.27% | 2.60 | 0.115 |
| | 1 | 6,920 | 2.56% | 2.85 | 0.126 |
| Figure, 100 | 0 | 4,462 | 1.81% | 1.73 | 0.078 |
| | 0.25 | 3,247 | 3.05% | 2.20 | 0.096 |
| | 0.5 | 3,083 | 3.85% | 2.21 | 0.111 |
| | 1 | 3,129 | 4.31% | 2.51 | 0.119 |

A quarter of a microbrick took a third off the brick count and nearly
doubled the discrepancy. Past a half the count stopped falling, because
larger pieces laid loosely blocked the pieces beside them. An Imported
form started with Simplify at 0, where the editor's other forms started
at 0.25. Every fit is now the one at 0, the first row of each mesh, and
the price went with the rest when the user put closeness first
(section 9).

The brick size works as it does for every form (section 9): the mesh is
stood at its size divided by the brick size, fitted there, and the
bricks are scaled back up.

#### A mesh's colours

A brick is one colour and a form's paint holds at most 32. A mesh has a
colour at every point of its surface, from its vertices or from a
picture laid over it. So the surface's colours are reduced to a palette,
and each brick is given the number of the palette colour nearest the
colour of the surface at it
([`core/src/mesh/colour.rs`](../core/src/mesh/colour.rs)).

The palette has to be the same on every computer, because a form saved
on one and opened on another is built again from the mesh. It is
therefore made with whole numbers and no chance, in four steps:

1. The surface is sampled at about 40,000 places fixed by the triangles
   alone, each sample weighted by the area it stands for.
2. The samples are gathered into 32,768 bins, eight levels wide in each
   of red, green and blue, which bounds the work whatever the mesh.
3. The bins are cut into as many boxes as there are to be colours. Each
   cut is made where it takes most off the boxes' summed squared error
   (the greedy rule of Wu, "Efficient statistical computations for
   optimal color quantization", Graphics Gems II, 1991, applied to the
   boxes of Heckbert's median cut, 1982,
   [doi:10.1145/965145.801294](https://doi.org/10.1145/965145.801294)).
4. Each box's mean colour is moved to the mean of the bins nearest it,
   up to twelve times over (k-means: Lloyd 1982,
   [doi:10.1109/TIT.1982.1056489](https://doi.org/10.1109/TIT.1982.1056489)).

Cutting each box at its median, which is the method the boxes come from,
was tried first and failed its test. A ball painted red, white and blue,
with a thin band of mixed colour between each two, came back white,
purple and lavender when three colours were asked for: the median put
pure red and pure blue in one box and the mixed colours in the other,
and k-means could not move out of that start. The usual way to start
k-means is from random colours (k-means++), which would need a random
number generator saved with the form to give the same palette twice. A
colour space built to match the eye, such as Oklab, would group colours
nearer to how they look, and needs cube roots, which the libraries of
different systems do not all round alike. Distances are measured with
red weighted 2, green 4 and blue 3
([Riemersma](https://www.compuphase.com/cmetric.htm)).

Bricks are then coloured without cutting the model's inside up. A cell
can be seen if the surface crosses it or if any of the six cells beside
it is not a full cube. Each such cell takes the colour of the surface
nearest its middle. The cells deeper in are never seen and are left
free to join whatever box reaches them, so the inside of a model stays a
few large boxes. A stretched piece takes the colour of the surface
nearest its own middle.

How many colours to start with was chosen by looking at the figure built
with 4, 8, 12, 16 and 32:

<img src="images/mesh/figure-4-colours.png" width="230" alt="The figure in four colours: its skin and the grass under it are the same olive, and its hair is the red of its shirt"> <img src="images/mesh/figure-12-colours.png" width="230" alt="The figure in twelve colours: brown hair, skin, a red shirt, blue trousers and green grass, each in two or three shades"> <img src="images/mesh/figure-32-colours.png" width="230" alt="The figure in thirty-two colours: as with twelve, and with two black eyes">

| Colours | What is seen | Bricks |
|---|---|---|
| 4 | skin and grass are one colour, and the hair is the colour of the shirt | 3,264 |
| 8 | every part has a colour of its own | 3,444 |
| 12 | each part has two or three shades, light to dark | 3,572 |
| 16 | as 12 | 3,730 |
| 32 | the eyes, a few bricks each, get a colour that was the hair's until then | 3,940 |

A form starts with 12. More colours cost bricks, since a box is one
colour, and the clustering spends colours by area, so a small feature
such as an eye is the last thing to get one.

#### Reading a mesh file

The readers ([`editor/src/import/`](../editor/src/import/)) are written
here and not taken from a crate. Each reads the small part of its format
that bricks can use, and each has to distrust what it reads, since a
mesh file may come from anywhere:

| File | What is read | What is refused or passed over |
|---|---|---|
| Binary glTF (`.glb`) | each mesh's triangles, strips and fans, set where the scene's nodes put them; points, vertex colours and texture coordinates of any number type; a material's base colour; a base-colour picture if it is a PNG inside the file | refused: sparse accessors, Draco and meshopt compression, a buffer outside the file. Passed over: a JPEG or WebP picture, and everything about a material but its base colour |
| Wavefront OBJ (`.obj`) | `v` lines, with a colour after the point if there is one, and `f` lines, cut into triangles | passed over: normals, groups, and the material file with its pictures |
| PLY (`.ply`) | text and little-endian binary; a vertex's place and its red, green and blue; a face's list of vertices | refused: big-endian files. Passed over: any other property or element, by its size |

Every count is checked before room is made for what it counts. A `.glb`
whose accessor claims four billion points in 36 bytes is refused as cut
short, in arithmetic that cannot wrap round. A file larger than 400 MB,
a mesh of more than 3 million points or 2 million triangles, a scene of
more than 100,000 parts, nodes nested more than 64 deep (which is also
how a node that contains itself is caught), and a picture of more than
4,096 by 4,096 pixels are each refused with the two numbers. A number
that is infinite or not a number, and a triangle that names a point the
mesh does not have, are refused too.

All of these failures, and the fitter's own, are one type
([`core/src/mesh/error.rs`](../core/src/mesh/error.rs)). A failure
carries its numbers and no words, and the wording of each is written
once, in that file.

A vertex colour in a `.glb` is taken as it is written. The format says
it is a measure of light, to be brought through the sRGB curve for the
screen. The programs whose files are opened here write the screen's own
bytes there, as OBJ and PLY files do, and brought through the curve
those came out pale. A material's base colour is brought through the
curve, by a table of 255 numbers in place of the power the curve is
defined with, so that every computer gets the same byte.

A file that is opened is copied into `Documents/brickloft/imports` under
a name made from its content (its FNV-1a hash as sixteen hexadecimal
digits, and its ending). A form says which mesh it is by that name
alone, so a save opens after the original file has moved, and a form can
never name a file outside that folder: a name of that shape has nothing
in it that a path could be made of.

#### Holes, thin sheets and pieces on a thread

The three shortcuts of the scanned route hold for a closed mesh. A mesh
made by a network from a picture is rarely closed: of 29 such meshes
(made by TripoSR, run by Lux3D on the author's machine) every one had
open edges, between 120 and 776 of them. Four kinds of mesh were made by
rule to stand for what such meshes have (`core/src/mesh/made.rs`): a ball
with two holes 53 and 25 cells wide, the figure from the chest up with
nothing underneath, a bowl and a plate a third of a cell thick, and a
ball with a lump hanging off it by a rod. Overlapping shells (three balls
run together, and the house) were already built correctly, since the
winding number counts a point inside two shells as inside.

**Holes.** At the rim of a hole the winding number is not a whole
number. It runs smoothly from its value on one side of the surface to
its value on the other, and the solid is taken to be wherever it is over
one half. That draws a skin across the hole, flat if the rim lies in a
plane. The skin passes through cells no triangle touches, so a run of
such cells can be part inside and part outside, and settling the run by
one number painted the whole of it one or the other. The mesh now knows
its open edges (an edge only one triangle has), and a mesh with any is
scanned with two changes. A run of untouched cells is tried at its two
ends and three places between. If those are all near one whole number
it is settled as before. If not, the winding number is worked out at the
corners of each of its cells: a cell with all eight corners inside is
full, and a cell with some in and some out is a cell of the skin, with
its 64 samples read off its corners and a piece fitted to them as to any
cell of the surface. Stretched pieces are then laid along the skin like
any other face. A cell that holds a triangle of a rim has the number
worked out at each of its samples, since near a rim it changes within
the cell by more than the triangles crossed account for.

**Thin sheets.** A cell takes the unit piece that agrees with most of
its samples, and for a sheet a third of a cell thick that piece is
nothing. So a cell left empty, or with only a tetrahedron in it, is
looked at again along the axis the surface most nearly faces. If the
line through the cell's middle goes into the solid and comes out again
within a cell's thickness, through faces that are nearly opposite, and
the middle of the two crossings is in this cell, the cell is filled with
a cube, and no stretched piece is laid over it afterwards. Each column
of cells across the sheet has one such cell. Two things were tried first
and are in the code's comments: judging the sheet straight in from the
nearest point of the surface left holes in a curved sheet, and filling
every such cell whatever piece it held made a sheet over half a cell
thick, which ramps fit well, rougher than before. The faces must be
within 18 degrees of opposite, so that the eave of a roof, whose two
faces meet at 27 degrees, stays a ramp.

**Pieces on a thread.** Loose pieces were already dropped by size. A
scrap that hangs on the model by a thread is not loose. With the
outermost layer of cells taken off everything, a neck two cells through
or less is gone, and what it joined falls apart into the body, which is
the piece of the most cells, and lumps. A lump smaller than the size
set is dropped with its layer. A part that is thin all along, such as a
chair's leg, has nothing left with its layer off and so is no lump: it
stays with what it is joined to. A mesh that looks made by a network
starts with pieces under 12 microbricks dropped.

<img src="images/mesh/holes-before.png" width="340" alt="A ball with a wide hole in its top, before: the hole is closed by a flat lid with a ragged edge, and a second hole in its side by streaks"> <img src="images/mesh/holes-after.png" width="340" alt="The same ball after: both holes are closed by a smooth skin of sloped pieces">

<img src="images/mesh/sheets-before.png" width="340" alt="A bowl and a plate a third of a cell thick, before: the bowl is scattered crumbs and the plate four strips"> <img src="images/mesh/sheets-after.png" width="340" alt="The same after: the bowl and the plate are whole, one cell thick, in steps">

| Mesh | Size | | Bricks | Discrepancy | Bare surface | Steps per surface cell | ms, 1 thread | Peak memory |
|---|---|---|---|---|---|---|---|---|
| Ball with two holes | 96 | before | 7,616 | 10.00% | 0.00% | 0.086 | 2,012 | 31 MB |
| | | after | 7,511 | 0.71% | 0.00% | 0.074 | 7,740 | 33 MB |
| The same, in blocks | 96 | before | 3,954 | 10.81% | 0.04% | 0.438 | 463 | 19 MB |
| | | after | 3,409 | 1.53% | 0.00% | 0.435 | 8,457 | 18 MB |
| Figure from the chest up | 100 | before | 2,567 | 2.51% | 0.00% | 0.116 | 743 | 21 MB |
| | | after | 2,589 | 2.41% | 0.00% | 0.108 | 3,533 | 21 MB |
| Sheets 0.6 thick | 117 | before | 5,114 | 40.77% | 0.00% | 0.248 | 1,101 | 14 MB |
| | | after | 5,640 | 44.15% | 0.00% | 0.282 | 717 | 15 MB |
| Sheets 0.3 thick | 117 | before | 1,466 | 87.73% | 16.43% | 0.164 | 1,098 | 13 MB |
| | | after | 4,201 | 182.65% | 0.00% | 0.631 | 848 | 15 MB |
| Three balls run together | 77 | before and after | 3,269 | 1.70% | 0.00% | 0.075 | 708 | 15 MB |
| Figure, closed | 100 | before and after | 4,462 | 1.81% | 0.00% | 0.078 | 1,792 | 29 MB |

Discrepancy is measured against the solid the winding number defines,
asked for at every sample with no shortcut. Bare surface is the share of
the mesh's surface with no brick in the cell a point of it is in or in
the 26 cells round that one. It is what shows a thin part left out: the
sheets a third of a cell thick had a sixth of their surface bare and are
now whole, at the price of a volume three times their own, which is why
their discrepancy rises. A mesh with holes takes three to four times as
long as it did, because its runs are tried at five places and its skins
at every corner; a closed mesh takes the same time and gives the same
bricks as before. The times were taken with the processor at 90 to 100%
from other work.

**Which way is up.** A file's kind says little about which way is up:
the program that makes most of the meshes opened here writes z up in
its `.glb` files, against the glTF text. So it is guessed when a file is
opened ([`editor/src/import.rs`](../editor/src/import.rs)). A mesh that
is coloured by its points and lies within 0.6 of the origin every way,
at least half a unit long, is taken to be made by a network, and z is
up: all 29 of the files above are told so. Any other mesh is looked at
for a flat underside: the axis along which the most of its surface lies
within a two-hundredth of its height of its lowest point. Tried on the
same 29 files with nothing else to go by, that put 17 the right way up,
7 on their sides and gave no answer for 5, so it is the second guess
and not the first. The setting stays in the panel for when both are
wrong.

#### Meshes a network made: what was tried on them

Five of the 29 real meshes were fitted 60 long in twelve colours: a
cottage, a chair, a dragon, a car and a barrel. Their bricks are rough.
The cottage's roof is one slope in the picture it was made from and a
field of mixed pieces as built, at 0.16 of a cell face of step for each
cell of surface, twice the made figure's 0.078. Three things were tried
against that, and measured.

**Smoothing the surface.** The mesh's points are moved towards the
middle of their neighbours and a little further back out, so many times
over (Taubin 1995,
[doi:10.1145/218380.218473](https://doi.org/10.1145/218380.218473)),
which takes bumps a few points across off a surface without shrinking
it. The bricks are fitted to the smoothed surface and judged against
the surface the file gave. It gained little:

| Cottage, 60 long, 12 colours | Bricks | Discrepancy | Steps per surface cell |
|---|---|---|---|
| as the file has it | 8,095 | 2.31% | 0.160 |
| smoothed 5 times over | 7,989 | 2.35% | 0.157 |
| 20 times | 7,879 | 2.39% | 0.151 |
| 40 times | 7,757 | 2.43% | 0.148 |
| 150 times | 7,656 | 2.56% | 0.145 |
| 400 times | 7,935 | 2.97% | 0.151 |

Forty times over is 4% fewer bricks and 8% less step, and no amount
does much better. The roughness is therefore not the mesh's small bumps.
It is the fitter choosing each stretched piece by the face nearest it,
on a surface whose faces all differ a little, which is what the made
lumpy ball showed too. Smoothing is kept as a setting, at 0 to begin
with.

**Colours.** The same cottage is 4,964 bricks with no colours and 8,095
with twelve: a painted surface changes colour from point to point
within what the eye sees as one colour, a brick takes its colour at one
point, and a box is cut wherever two specks meet. A cell whose colour
fewer than three of the coloured cells round it share now takes the
commonest colour among them. A feature three cells across keeps its
colour. Nothing about the shape changes:

| Mesh, 60 long, 12 colours | Bricks before | Bricks after |
|---|---|---|
| Cottage | 8,095 | 7,187 |
| Chair | 2,050 | 1,894 |
| Dragon | 4,997 | 4,362 |
| Car | 4,891 | 4,551 |
| Barrel | 4,490 | 3,944 |

**A price on bricks.** Simplify at 0.25 took the cottage without
colours from 4,964 bricks to 2,721, at 4.06% discrepancy in place of
2.31% and 0.172 of step in place of 0.160. It was the largest lever on
the brick count there was, and it spent closeness, which is why it was
later removed (section 9).

Finding the near-flat regions of the mesh and giving each one plane
was then built as a fitter of its own, described next. Laying a curved
region as one patch was not begun, nor were the two changes to speed:
the search for stretched pieces still tries every placement of every
size, and laying them is still on one thread.

#### Flat faces found whole: the Regions fitter

The Regions fitter ([`core/src/mesh/regions.rs`](../core/src/mesh/regions.rs))
is the scanned route with one step added after loose pieces are dropped.
It finds the mesh's flat faces whole, gives each the nearest plane that
bricks make exactly, and writes that plane into the cells round the face
in place of the mesh's own samples. The stretched pieces are then found
and laid as before, from samples that a long ramp fits exactly.

1. The surface in each cell the scan found is summed from the triangles
   that cross it, each clipped to the cell (Sutherland and Hodgman 1974,
   [doi:10.1145/360767.360802](https://doi.org/10.1145/360767.360802)):
   its area $`a`$, its summed area vector $`\mathbf{v}`$ and its middle
   $`\mathbf{c}`$. Its flatness is $`\lVert\mathbf{v}\rVert / a`$, which
   is 1 for a flat patch and 0.71 for the two sides of a right-angled
   ridge.
2. Regions are grown over the cells, the flattest first. A cell joins a
   region if its surface faces within 18 degrees of the region's summed
   area vector and its middle lies within 0.6 of a cell of the region's
   plane. A cell is held against the whole region and not against the
   cell beside it, so a region cannot creep round a curve a few degrees
   at a time. A region of fewer than 32 cells is let go.
3. Each region is given a whole-number normal $`\mathbf{n}`$. The normals
   tried are those the pieces have (a ramp's rise and run up to 12, a
   corner piece's three sides up to 6) within 10 degrees of the region's
   own, and of those nearly as close to the region as the closest, the
   one with the shortest pieces is taken. The offset $`t`$ is the median
   of $`\mathbf{n}\cdot\mathbf{c}_i`$ over the region's cells, and the
   roughness is a robust standard deviation (Rousseeuw and Croux 1993,
   [doi:10.1080/01621459.1993.10476408](https://doi.org/10.1080/01621459.1993.10476408)):

   ```math
   \sigma = 1.4826 \; \underset{i}{\operatorname{median}} \frac{\lvert \mathbf{n}\cdot\mathbf{c}_i - t \rvert}{\lVert\mathbf{n}\rVert}
   ```

   A region with $`\sigma`$ over 0.1 of a cell is taken to be curved and
   is let go. So is a region whose median cell disagrees with its plane
   in more than 5 of its 64 samples. Such a region is not a face of the
   solid: it is where a model's shells pass through each other and their
   triangles lie inside it. The mean and the root mean square were used
   first, and on the clean house the cells at a roof's edges, which hold
   a sliver of the gable or the eave, made a roof drawn exactly 0.09 of a
   cell rough.
4. Each offset is made a whole number $`d`$, the largest region first.
   Of the whole numbers within half a cell of $`t`$, the one taken is the
   one at which the plane meets the most of its settled neighbours on a
   line of the lattice, and of equals the nearest. Rounded alone, a
   roof's two slopes met between lattice lines and the ridge was cells no
   piece fits.
5. Each cell of a region and each of the 26 round it is given the solid
   under its plane, $`\mathbf{n}\cdot\mathbf{p} < d`$, in whole numbers at
   its 64 samples and 8 corners. A cell claimed by two planes takes what
   is under both where they meet as a ridge, and what is under either
   where they meet as a valley. Which it is, is read from which side of
   each plane the other region's middle lies. A cell claimed by three
   takes one of four joins, by how many of the three pairs are ridges. A
   cell claimed by four or more is left alone.
6. A cell keeps its own samples unless the planes, at the offset they
   were fitted at and before they were moved, agree with them. A face
   drawn flat ($`\sigma`$ under 0.002 of a cell, which a clean mesh's
   faces are to within the rounding of single precision) must agree in
   every sample, so that nothing of a clean mesh is flattened. A rough
   face may disagree in up to 20 samples. A cell no triangle crosses must
   also agree to within that with the planes as moved, or a plane carried
   a cell past where its surface curves away puts a face inside the
   solid.

What is wrong is then counted again against the mesh's own samples, not
against the planes written over them. A test holds that count to what
the bricks measure as on the lumpy ball, where 161 samples are wrong in
cells that neither the surface nor a plane crosses, under the thick ends
of stretched pieces.

The meshes measured are those of the table above, two meshes a network
made (a cottage of 197,228 triangles and a chair of 20,448), and a house
drawn as a network draws one (`made::rough_house`). That is the house of
the table above as one skin on a grid 96 steps long, with the distance
at every point of the grid put out by up to a tenth of a step (Rough) or
a quarter (Rougher), so that every triangle of its roof faces a slightly
different way. Each row was built at the closest fit (Simplify at 0,
when there was a Simplify) with no colours, and is timed on one thread
with the processor busy with other work:

| Mesh | Size | Fitter | Bricks | Discrepancy | Mean gap | Steps per surface cell | Unit sloped | ms |
|---|---|---|---|---|---|---|---|---|
| Rough house | 56 | Smoothed | 893 | 1.96% | 0.14 | 0.209 | 364 | 533 |
|  |  | Regions | 395 | 2.15% | 0.16 | 0.220 | 242 | 488 |
| Rough house | 70 | Smoothed | 1,327 | 1.96% | 0.14 | 0.195 | 420 | 775 |
|  |  | Regions | 369 | 3.31% | 0.20 | 0.226 | 158 | 702 |
| Rougher house | 56 | Smoothed | 2,641 | 2.82% | 0.18 | 0.214 | 1,479 | 648 |
|  |  | Regions | 693 | 3.09% | 0.17 | 0.233 | 368 | 691 |
| House | 56 | Smoothed | 10 | 0.00% | 0.00 | 0.000 | 0 | 124 |
|  |  | Regions | 10 | 0.00% | 0.00 | 0.000 | 0 | 147 |
| House | 90 | Smoothed | 65 | 2.75% | 0.25 | 0.110 | 14 | 315 |
|  |  | Regions | 74 | 2.82% | 0.21 | 0.119 | 14 | 465 |
| Gem | 48 | Smoothed | 133 | 0.00% | 0.00 | 0.000 | 0 | 46 |
|  |  | Regions | 133 | 0.00% | 0.00 | 0.000 | 0 | 55 |
| Gem | 77 | Smoothed | 1,030 | 0.32% | 0.07 | 0.022 | 390 | 126 |
|  |  | Regions | 1,030 | 0.32% | 0.07 | 0.022 | 390 | 145 |
| Box turned 20 degrees | 96 | Smoothed | 182 | 1.81% | 0.26 | 0.097 | 106 | 274 |
|  |  | Regions | 53 | 1.69% | 0.23 | 0.091 | 0 | 407 |
| Box turned and tilted | 96 | Smoothed | 3,545 | 0.90% | 0.13 | 0.051 | 1,715 | 601 |
|  |  | Regions | 3,545 | 0.90% | 0.13 | 0.051 | 1,715 | 681 |
| Sphere | 96 | Smoothed | 7,642 | 0.58% | 0.12 | 0.063 | 3,084 | 2,050 |
|  |  | Regions | 7,906 | 0.59% | 0.12 | 0.063 | 3,173 | 2,021 |
| Lumpy ball | 96 | Smoothed | 10,388 | 0.95% | 0.12 | 0.087 | 4,602 | 1,666 |
|  |  | Regions | 10,422 | 0.96% | 0.12 | 0.088 | 4,608 | 1,821 |
| Torus | 128 | Smoothed | 10,287 | 1.14% | 0.12 | 0.090 | 4,365 | 2,116 |
|  |  | Regions | 10,715 | 1.15% | 0.12 | 0.091 | 4,274 | 2,082 |
| Figure | 100 | Smoothed | 4,462 | 1.81% | 0.10 | 0.078 | 1,805 | 1,494 |
|  |  | Regions | 4,479 | 1.91% | 0.11 | 0.081 | 1,862 | 1,735 |
| Cottage a network made | 60 | Smoothed | 5,722 | 4.96% | 0.14 | 0.157 | 3,433 | 2,365 |
|  |  | Regions | 5,688 | 5.01% | 0.14 | 0.158 | 3,410 | 2,385 |
| Chair a network made | 60 | Smoothed | 1,352 | 5.11% | 0.16 | 0.127 | 547 | 571 |
|  |  | Regions | 1,321 | 5.23% | 0.16 | 0.131 | 532 | 592 |
| Lumpy ball, 499,848 triangles | 200 | Smoothed | 44,161 | 0.44% | 0.11 | 0.075 | 16,114 | 11,435 |
|  |  | Regions | 44,208 | 0.44% | 0.11 | 0.076 | 16,153 | 12,301 |

On the rough houses, Regions lays the roof as ramps 2 by 1 in courses
the length of the house. It takes a quarter to a half of the bricks and
a quarter to two thirds of the single sloped pieces, for 0.2 to 1.4
points more discrepancy, because each face is moved onto a lattice
plane, a wall by up to half a cell. At 70 the rough house's faces fall
between lattice planes, and moving them costs the most. The steps per
cell of surface rise by 5 to 16%. The box turned 20 degrees, whose faces
are flat and off the lattice, is 53 bricks in place of 182 and a little
closer.

Where every face is on the lattice (the house at 56, the gem at 48), the
bricks are those of Smoothed, brick for brick, and a test holds them so.
On the curved meshes a few small regions pass, and the discrepancy is
within 6% of Smoothed's (the figure, whose disc is flat, the most). On
the mesh of 499,848 triangles the fit took 12.3 seconds on one thread
against 11.4, of which finding the regions was 0.5, and the process's
peak memory was 148 MB against 152.

On the two meshes a network made, Regions changes little. The cottage's
roof is one slope in the picture it was made from. As a mesh it lies
0.39 of a cell from even its own best plane, measured as above: the
network drew it warped, not rough, and that is as curved as the faces
of the lumpy ball. Allowing $`\sigma`$ up to 0.3 lets 35 of the
cottage's regions through, and the cottage is then 5,465 bricks in place
of 5,722 at 5.94% discrepancy in place of 4.96%, while the lumpy ball
goes from 0.95% to 1.17%. (Those two were measured before the second
test of step 6 was added.) Roughness tells a noisy face from a curved
one, and cannot tell a warped face from a curved one. A warped roof
needs a plane chosen for it against the mesh, with the closeness spent
on purpose, and not a plane found in it. Regions is therefore offered
beside Smoothed and is not the usual fitter.

#### What it does not do

- With Smoothed, a plane that is not on the lattice is not moved onto
  it. The house at size 90 has walls and eaves between cells, and is
  2.75% out with a slot along its ridge. Regions moves large planes to
  the nearest lattice plane, the deformation Zhou, Chen and Xu's
  abstract describes, but only planes it finds flat; a face a network
  drew warped is left where it is.
- A ridge or a hip where two slopes meet is left to unit pieces. The
  hip and inner-corner bricks of section 2 are not offered.
- A curved surface gets no layout of its own.
- A sheet with one side only (a flag drawn as a single layer of
  triangles) is not built: nothing is inside it. A closed sheet thinner
  than a cell is built a cell thick, in cubes.
- A piece that hangs on the model by a neck more than two cells through
  stays, whatever it is, and so does a thread that is thin all along.
- The skin drawn over a hole takes its colour from the nearest triangle,
  since it has none of its own.
- The winding number uses the arctangent, which not every system's
  library computes alike to the last digit. A sample would be decided
  differently only where the number is within that digit of one half.
- A brick's colour is the colour at one point of the surface. Where a
  picture has detail finer than a brick, the brick has whichever colour
  that point fell on, not the average of what it covers.
- A small feature's colour is lost before a large one's, since the
  palette is chosen by area.
- A picture's colour and a vertex's colour are multiplied as bytes, not
  as light. The two give the same answer whenever either is white, which
  is the usual case.
- Changing which way is up reads and indexes the file again.

### 7.14 Glass

Glass glazes a sphere, an arch, a box, a circle or a spline lying flat: a frame of bars with
panes of the game's Glass material between them
([core/src/glass.rs](../core/src/glass.rs)). A sphere becomes a geodesic
dome, an arch a greenhouse, a box a hollow glass box and a circle a
round window; a spline is glazed as an arch is. Glass is plain or
stained, the second in pieces of many colours with lead round each.
This section explains how each cell is told frame or glass, how
the bars of each form are placed, and how a dome's windows are laid out
with 3, 5, 6 or 8 corners.

<img src="images/glass-dome.png" width="340" alt="A dome of radius 30 glazed with hexagons and pentagons in a dark grey frame"> <img src="images/glass-dome-octagons.png" width="340" alt="A dome of radius 30 glazed with octagons, with small square windows where four meet">

#### Why glass does not colour the plain form's bricks

A tile pattern (7.9) fits the form as it would be plain and then colours
its bricks. Glass cannot work that way, for two reasons. A pane is
thinner than the frame round it, so some of the plain form's wall is not
built at all. And the plain sphere and arch are laid as long facets
(7.2 and 7.3) that cross the bars at every angle, so a facet would be
part bar and part glass, and one brick has one material.

So glass is laid cell by cell. Three distance functions (section 5) describe the form: the wall, which is the frame's; a thin sheet at the
middle of the wall, which is the glass's; and the bars, as how far a
place is outside the nearest bar. For the user's own greenhouse the pane
is a microbrick thick in a frame two to four deep, and that proportion is
kept: the frame stands proud of the glass on both faces.

#### Each cell is frame or glass

Each cell of the form's box is told frame or glass by where its middle
lies: frame within half a bar of a bar's middle, glass elsewhere
(`Cell::told`). A frame cell is then laid against the wall, and a glass
cell against the sheet, in one of two ways (`Faces`). On a sphere or a
dome a cell is a whole cube where its middle is inside its solid, and
nothing where it is not (`Cell::kept`). On an arch or a circle it holds
whichever of the 30 unit shapes of the cell-by-cell fitter (7.1) best
matches its solid (`Cell::fitted`), and lone corner pieces are then taken
off (`drop_spikes`) and ramps stretched over gentle slopes
(`stretch_ramps`), each stretched ramp taking the part its middle cell
is. For example, a cell at the middle of a hexagon is glass, and is kept
only if it lies in the thin sheet at the middle of the wall; a cell on a
bar is frame, and is kept anywhere in the wall, which is thicker. The
frame's cells are joined into bricks among themselves and the glass's
among themselves (`merge`), so that no brick is half glass.

Telling the cells apart before laying them keeps the frame and the glass
from overlapping: each cell belongs to one part. The side of a bar, where
frame meets glass, is therefore a step of whole cells on every form: a
sloped shape comes only where the wall's or the sheet's own surface
crosses a cell. Fitting the cells at a bar's side against frame and glass
together, so that the side sloped with ramps and corner pieces, was a
fifth closer to the bars built exactly and cost a tenth more bricks, and
the user found it looked worse.

A dome's own faces were first fitted with the unit shapes too; the user
found that its ramps and wedges gave the dome an uglier outline and made
it look less symmetric, and asked for cubes alone. A cell decided by its
middle alone has a mirror image decided the same way, so a glazed dome
is the mirror image of itself wherever its tiling is. Shown the
greenhouse and the round window in cubes, the user asked for their
sloped faces back, as their own examples have them, so those two keep
the fitting of the first version. The sphere without glass is fitted as
before (7.3), with its sloped pieces.

Where the faces are cubes, the samples of the cell-by-cell fitter are
still counted where the form's surface crosses a cell, but only to
measure the fit: the discrepancy is the samples the cube, or the empty
cell, gets wrong.

Each brick's part is its colour number (`Built::shades`): 0 for the frame
and 1 for the glass. The editor writes a brick of part 1 as the game's
Glass material and every other as plastic (`glass_stuff` in
[editor/src/brz.rs](../editor/src/brz.rs)).

#### The pane's thickness, and the narrowest bar

On a curve the sheet of glass is 2 cells thick. A sheet one cell thick
at an angle to the grid leaves holes: where it passes between the
middles of two cells, neither middle is inside it, and both are left
empty. On a box or a circle the sheet lies along the grid and is 1 cell
thick where the wall's depth is odd and 2 where it is even, so that it is
always at the middle. A round window, a box glazed as one window and
each wall of a glass box are built at least 3 deep whatever their size
(`glass::LEAST_WINDOW`): at a depth of 1 or 2 the pane would fill the
whole depth and be as thick as its frame. A box 1 or 2 through grows a
cell on each face, so that its middle stays where it was. A bar that runs at an angle to the grid is 2 cells
wide at the least for the same reason: a band of cells whose middles lie
within half a bar of a line is unbroken only if the bar is as wide as a
cell measured across the line, which is up to $`\sqrt 2`$ at 45 degrees.

#### Posts and rails, and where they go

The bars are of two kinds, each with a width of its own: posts, the
upright ones, and rails, the ones across. A pane's width is the space
between two posts, and its height the space between two rails. On a box
the bars along x and y are posts and those along z are rails, so a side
wall's panes are as wide and as tall as asked and the roof's and the
floor's are the width both ways. On an arch the ribs are posts and the purlins rails; on a dome the
bars are posts and the rim a rail; on a circle the spokes are posts and
the rings and the rim rails.

On a flat length, such as a face of a box or the depth of an arch, the
bars stand at both ends and evenly between. With a length of $`L`$
cells, bars $`w`$ wide and a pane asked to be $`p`$ wide, the number of
panes is

```math
n = \mathrm{round}\left(\frac{L - w}{p + w}\right)
```

held so that no pane is narrower than 6 or wider than 64 (`panes`). In
words: the length less one bar is shared out as pitches of a pane and a
bar. For example, a wall 297 long with posts of 3 and panes 30 wide has
$`n = \mathrm{round}(294 / 33) = 9`$, the nine bays of the user's
greenhouse, and the same wall 39 tall with rails of 1 and panes 18 tall
has $`n = \mathrm{round}(38 / 19) = 2`$, its two rows. Bar $`k`$ starts
at $`\mathrm{round}(k (L - w) / n)`$, counted from the nearer end, so that
the bars are their own mirror image about the middle (`bars`). When
$`L - w`$ is odd and $`n`$ even, the middle bar would stand half a cell to
one side, so $`n`$ is moved by one to an odd number.

Along the curve of an arch the same count is made on the band's length,
measured along its middle, and the purlins are placed where they fall
(`middles`). A place in the band is given its length along it by the
nearest point of the band's middle (`Stroke::nearest`).

#### The glass box

A glazed box, solid or not, is a hollow glass box when every side holds
two walls with a gap of at least a cell between them (`has_room`): each
side longer than twice the wall, where the wall is the box's Thickness
held to at least 3. Each of the six faces is then a wall of its own, with
the frame round its edge, the bars across it and its panes at the middle
of its depth, and the inside is empty. A cell in two walls at once is on
an edge or a corner of the box, and is frame. With the glass's solid
floor, the lowest wall is all frame, as a greenhouse stands on solid
ground; without it, which is the usual, all six faces are glass. A box
that fails the test, such as a pane 20 by 1 by 16, is one window through
its shortest length, as before.

Each face counts its bars along its opening, the part inside the walls
that cross it at its edges, with those walls standing for the two end
bars (`framed`). Counted along the whole side, as a window is, each pane
next to an edge lost the part of it that the wall covered: with walls of 3
and posts of 2, a cell. Two faces that share an edge have the same
opening along it and so the same bars, which meet at the edge.

#### The round window

A circle's window has a rim round its edge, a boss at its middle, rings
between them and spokes from the boss outwards, after the round window
the user built: a ring, a cross of bars through the middle and a boss.
The rings are placed from the boss to the rim as a wall's rails are, the
pane's height apart. Between each ring and the next there are as many
spokes as keep the panes about the pane's width round their outer edge:
four, a cross, at the least, and doubled as often as that needs from the
ring inside, so every spoke runs on from the ring where it starts out to
the rim. Distances are taken in the quarter of the face the place is in,
folded over both axes, so that a place and its mirror image are the same
numbers to the last digit.

A spoke along an axis of the face is a whole number of cells wide, odd
about a cell's middle and even about a lattice point, a width that is not
being made one wider: with its edges half way through a row of cells,
each of those cells is a coin toss between frame and glass along the
spoke's whole length. And the window's outline is pushed out by 0.15 of a
cell, the least of the swells of 7.3, so that a disc whose edge passes
through the middle of the row of cells at each of its four ends keeps
that row, as the plain disc does.

An arch's band and a circle's outline are the same in every slice through
their depth, so each cell of the outline is decided once for each way a
slice can have it, and the slices take one or the other (`pushed`).

#### Glass on an arch's legs

A plain pier is the arch's band run on down to the ground as one stroke
(section 7.15), so the greenhouse needs nothing new to glaze it. The
purlins are placed along the band's middle from end to end, which now
runs down each pier: they run on down the piers as the walls' rails,
and the one at each end is a sill on the ground. The ribs are slices of
the band across its depth and become the walls' posts, in line with the
roof's. The wall a cell is laid against is the arch's whole outline, with
the rectangles that square its ends above a slanted springing; the sheet
of glass is still the band's middle. A column cannot hold a pane, so on
columns only the roof is glazed, and the columns, plinths and imposts are
laid as frame.

An arched window stands on columns too (the user, 2026-11-20). Its head is
the band cut level at the springing, as on an open arch on columns, and
sits on the imposts or the capitals. Its opening is the head's outline
over a rectangle between the columns' inner faces, their widest (a base
or a capital may stand out past the shaft's diameter), down to the
ground, stepped in round each plinth and impost; each straight side a
quarter of a cell inside the part it runs along, so that the window's
outline, swollen a little to keep a cell half in it, takes no sliver of
a leg's cell. The posts and rails are laid between the columns' faces,
and the sill on the ground. In each row of cells across a column, up it
and through the depth, cubes of frame fill the cells from the column's
innermost cell to the opening's side, so no pane meets a curved shaft.
The other way, an opening that follows the shaft, would cut the grid of
bars round each swelling and fluting and leave panes a cell wide beside
it. A filled arch without glass takes no column: it is a wall.

#### The arched window

A filled, glazed arch is a window whose head is the arch's own curve. Its
outline is the band and everything the band encloses, down to the line
between its feet or, on legs, to the ground. The band is the frame; a
sill a rail tall runs along the bottom. As a round window is, it is
glazed through its depth, held to at least 3 deep, with the pane a cell
thick at the middle (two cells at an even depth) and the frame proud of
it on both faces; each cell is frame or glass by its middle.

Below the springing the opening is barred as a box's face is: posts the
glass's width apart and rails its height apart, with a rail along the
springing line. The head is barred one of two ways, chosen by its height
against its width. A head at least two fifths as tall as the window is wide (a
round or a pointed arch) is laid as a cathedral window's: the posts run
on up as mullions until they meet the band, and a band of tracery a rail
wide follows the arch a pane's height inside the frame. A flatter head
(segmental, elliptical, a low triangle) is laid as a round window's:
spokes from the middle of the springing line out to the arch, about the
glass's width apart where they meet it, and rings about the same middle.
The rule is a proposal awaiting the user's ruling, and is one function
(`glass::head`) so that it can be changed.

#### The tilings of a dome

A dome's windows have 3, 5, 6 or 8 corners, each number its own tiling
of the sphere ([core/src/glass/tiling.rs](../core/src/glass/tiling.rs)).
Every tiling is kept the same way, as the edges of its windows, each an
arc of a great circle between two places on the sphere. A place's
distance to the nearest bar is its distance to the nearest edge: from the
plane of the edge's great circle where the place lies between the edge's
ends, and from the nearer end where it does not. The plane passes
through the dome's middle, so this is a true distance in cells at any
depth in the wall. The edges are filed in buckets by their middles, so
that the few near a place are found without looking at them all.

| Corners | The tiling | Its fewest windows |
|---|---|---|
| 3 | triangles: a tetrahedron, an octahedron, or an icosahedron whose faces are cut into smaller triangles, whichever has its windows nearest the asked width | 4 |
| 5 | pentagons: the dodecahedron | 12 |
| 6 | hexagons, with the twelve pentagons a sphere tiled so must have | 12 pentagons and 30 hexagons |
| 8 | octagons, with a small square where four meet and a triangle at each of the cube's eight corners | 6 octagons and 8 triangles |

The hexagons are the geodesic dome's own layout. An icosahedron's twenty
triangles are each cut into $`f^2`$ smaller ones, $`f`$ being the
frequency, and their corners pushed out onto the sphere: $`10 f^2 + 2`$
places. Each window is the part of the sphere nearer its place than any
other (its Voronoi cell), so its edges join the middles of the two small
triangles either side of each side of a triangle. Where five triangles
meet, at the icosahedron's twelve corners, the window is a pentagon, and
elsewhere a hexagon. At frequency 1 every window is a pentagon, which is
the dodecahedron. The icosahedron is the one with corners at
$`(0, \pm 1, \pm\varphi)`$, turned about x so that one corner is straight
up: a pentagon crowns the dome, and the tiling is its own mirror image
across x. The middles of neighbouring windows are $`R \arctan 2 / f`$
apart over the surface, so the frequency is

```math
f = \mathrm{round}\left(\frac{R \arctan 2}{p + w}\right)
```

held to the pane limits and to between 2 and 63.

The octagons lie over a grid of squares on a cube pushed out onto the
sphere, each face cut into an odd number of squares of equal angle each
way, so that an octagon crowns the dome. Each square of the grid is an
octagon whose corners are $`k = 1 / (2 + \sqrt 2)`$ of a square along
each side from its corners, which makes the octagon's eight sides equal
(the side along the square's edge is $`1 - 2k`$ and the slanting one
$`k \sqrt 2`$). Where four squares meet, their four slanting sides make
a small square window; where three faces of the cube meet, a triangle.

These four are the numbers the user chose for the slider. The squares
of the grid alone, once offered as 4 corners, were taken out with them,
and there is no tiling of a sphere by heptagons, regular or mixed with a
few of another shape in a pattern.

Every place of a tiling is rounded to a fine grid once it is made, so
that a place two faces share is the same number from both, and a tiling
that is its own mirror image is so to the last digit.

#### Fewer corners on a smaller dome

The number of corners asked for is a most. As a dome gets smaller, the
windows of each tiling get smaller with it, and below about 6 cells
across between bars a window is a blob in a ring of frame. So a dome
takes the most corners, of 8, 6, 5 and 3 and no more than asked, whose
smallest window at the fewest windows its tiling can have is still 6
across between its bars (`corners_used`). The fewest windows' widths,
from the middle of one to the middle of the next, are 109.5 degrees for
the tetrahedron, 63.4 for the dodecahedron, 31.7 for the hexagons at
frequency 2, and about 21.5 for the triangles at the cube's corners among
the octagons. A tiling whose fewest windows are $`\theta`$ radians apart
fits a dome of radius $`R`$ with bars $`w`$ wide when
$`R \theta - w \ge 6`$, so with posts of 2 a dome has:

| Radius | Corners, asked for 8 | Asked for 6, the usual | Asked for 5 |
|---|---|---|---|
| 21.3 and over | 8 | 6 | 5 |
| 14.5 to 21.3 | 6 | 6 | 5 |
| 7.2 to 14.5 | 5 | 5 | 5 |
| under 7.2 | 3 | 3 | 3 |

The tetrahedron's four windows are the largest any tiling has, so the
smallest domes are triangles and always have a frame, however small their
windows are.

#### A dome's rim and an ellipsoid

The flat cut of a dome or a segment is put on a lattice plane, the face
above the row of cells it would cut through, as the plain dome's is (7.3),
so the bottom row of cells is whole. Each cell within a rail of the cut is
frame, which gives the dome its ring to stand on. An ellipsoid is laid
out as the sphere of its shortest radius squashed to it, so its bars are
wider along its longer axes in proportion.

#### A rotunda, a vault and a round greenhouse

A vaulted sphere's glass (`glass::rotunda`) is the same wall and sheet,
measured on the vaulted solid. Its bars follow the part of the surface a
cell's middle is on, told by which axes it is within the straight core
along. On the round part, the dome's tiling at the place measured from
the core, so the two halves of the tiling are at the two ends. On a
straight part along one axis, a greenhouse's bars: across it, at even
steps of length with one at each end where it meets the round part (rails
up a wall the panes' height apart, ribs along a barrel the panes' width
apart; `middles`), and along it, evenly round its axis (posts round a wall
the panes' width apart, purlins round a barrel's arch the panes' height
apart). The tiling is not carried on along a straight part: there it is
the same line all the way, and an edge of it that ran near the join would
make a whole wall frame. The bars round an axis are a multiple of four,
from a side, so one stands at each side and at the crown; each place is
folded into the first eighth of the turn before it is measured, which the
bars are their own mirror image into, so a cell and its mirror image are
measured with the same numbers. Where a straight part runs along two axes
at once (a tall and long vault's flat side walls), it is barred across
each.

A filled circle with Glass lying flat (facing Z) and deeper than 1.5
times the depth a circle starts at, 2, is a round greenhouse (`rotunda::round_house`; the user,
2026-11-22): the same solid, standing up along the axis the circle faces,
its walls the circle's Depth tall, from the cells the plain circle's depth
fills, its wall the Thickness centred on the circle's line, under a roof.
A dome roof is the rotunda's, as tall as the radius. A cone, as tall, and
a flat lid within the walls' height are measured as the walls and the
roof's plane together, the larger of the two distances; a place is on the
roof where the roof's is the larger at the middle of the wall. The roof's
bars are the walls' posts carried on up as rafters, and rings the panes'
height apart along the roof from the eave.

#### Glass on a spline

A spline whose points lie in one plane along the grid is laid by the same
code as an arch: section 7.2 makes both a flat outline pushed through a
depth. Its band is glazed as a greenhouse is: purlins across the band at
even steps of length along its middle, ribs as slices of the depth. A
spline standing upright with its depth running up is then a curved glass
wall, its purlins the upright mullions and its ribs the rails. A filled
spline is a window of its outline (`glass::outline`): a rim a rail wide
round the edge, at least 2 because it runs at every angle, and posts and
rails across the opening, counted from the middle of the outline's box so
that a symmetric outline is glazed symmetrically. It is the arched
window's glazing without the head and the springing, which an outline
drawn freely does not have. A spline out of its plane, or a round tube,
has no band or outline to glaze, and `glass::settle` takes its glass off
before it is built and says why.

#### Stained glass

Stained glass is the Glass texture's second kind
([core/src/glass/stained.rs](../core/src/glass/stained.rs)). The user
asked for it as a kind of glass and not a texture of its own (2026-11-19),
and for lead round each piece, as real stained glass has, and not a grid
laid over the colours.

A stained form is laid in three steps. First its cells are fitted exactly
as the plain form's are: each cell against the frame's solid and against
the glass's, by the same code. Then the face is drawn as a map of
coloured pieces, a `Picture`: for each cell of the face, which piece it is
in, and for each piece its colour. Last, each cell is told lead or glass
from the map, and takes the shape it was fitted with as frame or as glass.
Because the shapes are fitted before any colour is chosen, no colour
changes a cell's shape. A stained form differs from the plain one only
where a cell is lead or frame in one and glass in the other, and a
window's outline, its sloped cells, is the plain window's in every slice
of its depth. The test `stained_glass_keeps_the_plain_forms_outline_and_shapes`
checks this on every form stained glass is offered on, for every subject.

The lead is drawn from the map (`Picture::lead`). A cell is lead where a
cell of another piece lies within `width / 2` of it on its low side, or
within the rest of `width` on its high side, along x or along y. Across
each edge between two pieces that is `width` whole cells, chosen by the
cells' middles alone, the rule that lays plain glass's bars. Plain glass
lays a bar as the cells whose middles lie within half its width of the
bar's line, and a line one cell wide laid so falls apart at 45 degrees
into cells that touch only at their corners, which is why a plain bar at
an angle is at least 2 wide. The lead of 1 does not fall apart, at any
angle: of two cells of different pieces side by side, the lower always
has a cell of the other piece on its high side, and is lead. So no two
pieces meet without lead between them (the test `lead_runs_round_every_colour`),
and a picture's curves can be leaded at 1. The face's own edge has no
lead of its own here: it is the frame round it, which plain glass has
too. Ramps are stretched over gentle slopes (section 7.1) shape first,
exactly as plain glass stretches them, and each stretched ramp is then
one colour, its middle cell's. A colour's or a lead's edge on a gentle
slope therefore comes at the end of a ramp's run and not at a cell, and
where a ramp crosses a lead line, two colours touch there: on the usual
stained greenhouse, 44 of some 20,400 faces between cells of glass. The
alternative, stretching a ramp only over cells of one colour, cut the
plain form's long ramps into one-cell steps, which changes the form's
shape; the user's rule is that a texture must not.

What the map holds depends on the face.

| The face | The map |
|---|---|
| a flat face at least 24 microbricks across in its shorter direction: a round window, an arched window, a spline's outline, a box's face | a picture drawn by rule (Cathedral, Grisaille or Rose), or for Any the cathedral rose or coloured pieces as the seed chooses |
| a smaller flat face, or Geometric asked | coloured pieces: a box's square quarries; a grid of quarries in a round or arched window, a ring or an outline, coloured as their own mirror image |
| a band: a greenhouse's roof, a spline's | stripes along the curve (ribs a piece apart along the depth, lead across the curve only at the feet) or across it (purlins a piece apart round the curve, ribs only at the two ends); or random pieces three times as long round the curve as along the depth, so that the colour changes mostly along the straight depth |
| a sphere or a dome | the plain geodesic panes, each one colour |

**Why 24.** At 24 across a rose has four to six petals of 4 or 5 cells
round a gold middle of 6. A lead of 1 takes its share of every piece, and
that is about the least at which the parts still read as a flower. At 12
a petal would be a cell or two. The old plan's tiers were one colour a pane under about 12
across and a subject from about 24; here every face under 24 is coloured
pieces, which at 12 and under is a few pieces each of one colour, the
first tier. A round window of radius 12 is just large enough.

**Stripes.** Under Geometric, the pieces may be stripes. On a flat face
each cell's stripe is counted from the middle of the face across and from
its bottom up, `piece + lead` apart measured across the stripes
(`stained::stripe`): upright stripes by the first, level ones by the
second, diagonal ones by their sum over the square root of two, at a
slant the seed chooses. The stripes are pieces of the map like any
others, so the lead runs between them by the same rule, and a lead of 1
parts two diagonal stripes as it parts any two pieces. On a band the
frame is the plain greenhouse's, its ribs and purlins a pane apart and
the whole wall, and the lead lies in the pane's cells alone: along the
curve, lead a piece apart along the depth, and across the curve none but
the feet's purlins; across it, lead a piece apart round the curve, and
none along the depth but the end ribs. The lead's cells are laid against
a sheet a cell thicker than the pane's on each face, so that where the
pane's face crosses a cell the lead's is fuller, and a ramp of the pane
stretched along its prism stops at the lead. Until 2026-11-20 the lead
was ribs and purlins of the whole wall a piece apart: on a band thickened
to stand on columns each strip of glass sat at the bottom of a slot, and
the glass was seen only where the eye looked straight down the slots, at
the middle of the depth (the user's report). The test
`a_stained_greenhouse_is_the_plain_ones_frame_on_any_band_and_on_columns`
holds the frame to the plain one's on bands 4, 6 and 12 thick and on every
order of column. A diagonal stripe on a band would cross the run of every
ramp on the curve's gentle slopes; the user decided against it
(2026-11-19), and a band asked for one is striped along its curve, with a
note. On a dome the panes are coloured by the height of their middles, in
bands a pane and a bar tall: rings of whole panes, so the dome is its
plain frame and panes still.

The stripes' colours (`stained::stripe_colour`) are taken in runs as long
as the set: each run is every colour once, shuffled from the seed and the
run's number, and where a run would begin with the colour the last ended
on, its first two are swapped. So every colour is used, no two
neighbouring stripes are alike, and with three colours or more there is
no period (with two, the only such order is the two in turn). Any stripe's
colour is worked out from its number alone, a shuffle of at most eight,
so a stripe is the same colour wherever it is asked for, with no table
of stripes kept.

**Why bands and domes have no picture.** A band's surface curves along
its length. A picture there has edges at every angle across the curve,
and each edge changes colour at a different cell of the curve's
staircase of ramps and wedges, which breaks the smooth line the sloped
bricks make. The user asked that a texture not "significantly alter form
topology or shape" and that colour changes be kept off a curve where they
would. So a band's pieces are stretched along the curve and its colour
changes come where the surface is straight; the test
`a_greenhouse_changes_colour_less_round_its_curve_than_along_its_depth`
measures this. A dome's panes are already pieces, and the user asked for
them coloured and otherwise unchanged ("the exact same algorithm as the
glass but would be coloured", 2026-11-19).

**The pictures** (rebuilt on 2026-11-20 from the written research,
brickloft-notes/windows-research/report.md). A picture is drawn in four
steps, each in its own file of `core/src/glass/`: its parts by rule
(`cathedral.rs`, `grisaille.rs`, or `stained.rs` for the Rose), their colours (`palette.rs`), its cut into
pieces (`cut.rs`), and its lead (`stained::Picture::lead`).

A *Floral* rose, laid out as one of three measured roses, was removed on
2026-11-23 with the Pictorial family, when pictures of things moved to
the Canvas (see "The Canvas: a face drawn from a picture" below).

*Grisaille* is white glass in upright lozenge quarries, each one piece,
with two stems winding up the window as each other's mirror image (round
a round window, round a ring of it), crossing on its middle line once a
wave, a leaf on the outer side of each crest and a boss where they
cross, and the border a coloured fillet (report 3.3 and 5.2f). Its
quarries are 1.5 times the Piece size across and half as tall again: the
report gives a period of 6 to 8 and a dark share of about 0.15, and at a
lead of one cell a lattice of 6 to 8 is a quarter to a third lead, so
the dark share is kept. A round window under about 54 across has no room
for the scroll, and the note says so.

*Colours* come from shares (`palette`): each colour family's share of
the glass as measured on photographed windows (report 4.4); a grisaille
is nine tenths white, and a Cathedral rose is led by deep blue and
violet. A picture's parts
are coloured largest first, each in the family furthest below its share
so far among those no part beside it has, unless that family has room
for less than three quarters of it (`palette::colour_groups`). Random
pieces are drawn from the first Colours of the set. A Period setting once
chose among the 13th, 14th and 15th centuries' shares; it was cut on
2026-11-24 at the user's request.

*The cut* is the report's rule for a mosaic (5.1): points thrown as darts
about 6 cells apart across the drawing and twice that along it (from the
Piece size), each cell joined to the nearest point of its part by that
stretched distance, and a sliver joined to the piece beside it. The
drawing's direction is the rose's own (out along a long compartment,
round a short one) or, elsewhere, along the edge of the part nearest
the cell, so that pieces lie along a part's outline. Every change of
colour is then on a lead line, as real glass needs (report 4.1), since
each piece lies inside one part. A patch of one or two cells, where an
edge drawn by rule passes between cells, is joined to the part round
it first. A border, where asked, is a band of pieces round the picture:
square, with gold corners, on a box's face; cut by the angle in a round
or arched window. On a box, each face draws its own picture from a seed
of its own, so the box shows six and not one six times; a face too small
for a picture has quarries.

A picture from a file or from the generator is the Canvas's, drawn by its
own method, cell by cell, as "The Canvas: a face drawn from a picture"
below describes.

**Fallbacks.** A picture asked for where none can be drawn is not drawn
as something else silently. `glass::settle` runs before the form is
built, as a pillar's order and an arch's column are (7.15 and 7.16), and sets
the Subject to Geometric with a note saying what was built and why. The
editor shows the note under the glass until the form's size or the
subject changes, and MCP tells it as `glass_set_because`. Any never falls
back: it asks for nothing in particular, and the panel names the subject
the seed chose.

**Cost.** The map keeps a piece number and a lead flag for each cell of
the face, five bytes, and is made once for the face, not for every slice
of the depth. A round window
of radius 40 with a picture is drawn in a few milliseconds more than the
plain one. The parts are joined into bricks a part at a time over the
whole box, at most nine passes; plain glass's two are joined exactly as
before, and its bricks are pinned unchanged
(`plain_glass_is_unchanged`).

#### The Canvas: a face drawn from a picture

A Canvas ([core/src/canvas.rs](../core/src/canvas.rs)) is a Texture of
its own that lays a picture on a form's flat faces: a box's sides, a
filled arch, a circle or a spline's filled outline, never a sphere. It
was stained glass's Pictorial family until 2026-11-23, when the user
moved it ("It is an image to bricks converter, so it belongs in a
different place"). A Canvas is laid out as the glass above is
(`canvas::glazed`): the form is treated as a stained-glass window with a
frame and no border, and the colour of each cell of its face comes from
the picture instead of from a stained-glass design. The glass layout
already finds every flat face these forms have, keeps the form at least
3 microbricks deep, cuts an edge on the slant inside one layer of cells
and joins each colour's cells into the fewest bricks. Laying plain
bricks some other way would repeat all of that code. With no picture yet
the face is one off-white colour (`canvas::BLANK`).

**Which faces have a canvas.** Every flat face large enough to show a
picture has one of its own
([core/src/canvas/faces.rs](../core/src/canvas/faces.rs)), as the user
asked on 2026-11-24: "each face gets a canvas, assuming it is beyond the
minimum length, width, and height". An arch, a circle or a spline has
two faces, its front and its back. A box has six, and the sides across
each of its axes have a canvas where their opening, inside a rim 3
microbricks wide (`faces::SKIN`), is at least 8 microbricks each way
(`faces::LEAST_FACE`), so a box 14 or more each way has a canvas on
every side. Below 8 a picture shows as a few blots. The sides across a
box's shortest length always have one, as the single window through a
box had before. A face is named by the side it looks out of (front,
back, left, right, top or bottom), which stays the same as the form is
resized, so the panel and MCP can list the faces the form has at any
moment and a face's own picture can wait for the face to come back.

**How deep the picture lies.** The user asked that "the canvas remains
2-4 microbricks indented into the face with borders at the sides" at any
depth. Each picture is a pane, one layer of cells, set `faces::INSET`, 2
cells, in from its face, so the frame stands 2 microbricks proud of it.
A form too thin for two such panes has one, which then serves both
faces. `faces::panes` gives the layer of the front pane and of the back
one, counted from the front, for a depth of `len` cells:

```rust
pub fn panes(len: i32) -> (i32, i32) {
    (INSET.min((len - 1) / 2).max(0), (len - 1 - INSET).max(len / 2).min(len - 1).max(0))
}
```

Read plainly: each pane is 2 in from its own face where the depth has
room, and otherwise as near the middle as keeps the front pane before
the back one. A depth of 3 gives layers (1, 1), one pane at the middle;
4 gives (1, 2); 5 gives (2, 2), again one; 6 gives (2, 3); and 40 gives
(2, 37). A single pane is seen from both sides and is named by the face
it reads the right way round from (`Face::seen`: the front, the right or
the top), so a thin slab lying on the ground reads right from above. A
face seen from the back, the left or the bottom has its picture laid
mirrored (`Face::mirrored`), so it too reads the right way round from
outside.

**One picture per face.** The Canvas's **One picture per face** setting
(`Canvas::per_face`) lets each face have a picture of its own: "a mode
which lets you assign a different canvas image per face" (the user,
2026-11-24). The pictures are kept on the form as a list of faces and
pictures (`Spec::face_pictures`), saved as one `face_picture` line each.
`faces::picture_of` gives the picture a face is drawn from: its own,
where the setting is on and the face has one, and the form's otherwise.
A face's picture stays in the list while the face is too small for a
canvas, so it comes back with the face.

**Transparency.** The Canvas's Transparency, 0 to 10, plays no part in
building: the bricks are the same at every value (the core test
`transparency_changes_no_brick_and_zero_is_opaque`). It sets only how
opaque the face's bricks are, both on screen and in the file written for
the game (their alpha, `canvas::alpha`). At 0 they are fully opaque,
plain bricks in the picture's colours; from 1 to 10 they are glass, with
the same steps of clearness as the glass textures (`glass::alpha_clear`).
A change of Transparency therefore recolours the bricks already built and
builds nothing.

**Placing the picture.** The picture covers the face from its middle,
keeping its proportions, so it fills the face and whatever reaches past
the face's proportions is cut off at two sides (`picture::place`).
Nothing in the picture is looked for or cut out of it: a photograph of a
window that shows the wall round it builds the wall too. The generator is
asked for the subject alone, flat and seen from in front, in the face's
own shape ([generator.md](generator.md)), and that is where a clean
picture comes from. A picture is kept at most 640 pixels along its
longer side (`picture::KEPT`), shrunk once when it is read, so a face
200 across has about three pixels a cell.

**Two styles.** The Canvas's **Style** chooses how the picture becomes
bricks (`canvas::Style`). Pixels, the style a Canvas starts in, lays the
picture in square blocks. Geometrize first redraws the picture as
flat-colour shapes and then lays the shapes. The user set the order on
2026-11-24: "Can we ensure that the Geometrize stylization is opt-in,
that the algorithm type (e.g., circles/trapezoids) can be chosen from a
dropdown when Geometrize is selected, and that the fallback is just
trivial pixelation at decreasing resolutions". Each style has its own
slider ([core/src/canvas/settings.rs](../core/src/canvas/settings.rs)):
**Block size** for Pixels, in cells, 1 at first, and **Detail** for
Geometrize, 12 at first. The two once shared one Detail, which had to
start at a different value for each style and be turned into a block
size for Pixels; the user chose a slider of its own on 2026-11-24.

**Pixels.** The face is cut into square blocks of $`b`$ cells a side,
$`b`$ the Block size, 1 to 21. The blocks are centred on the face's box
(`picture::block_start`). Across a face $`W`$ cells wide, $`n`$ blocks
cover it, the fewest with $`n b \ge W`$, and the first starts

```math
s = \frac{n b - W}{2}
```

cells before the face, so that the blocks the face's edges cut are cut
alike at both sides. Where $`b`$ is odd and $`n b - W`$ is odd, one block
more makes the difference even; where $`b`$ is even and $`W`$ odd, no
whole number of cells centres the blocks, and the two edge blocks differ
by one cell. Counted from the face's lower left corner, as before
canvas109, a picture that is its own mirror image was laid with a part
block at one side only (test
`pixels_blocks_are_centred_so_a_mirrored_picture_lays_a_mirrored_face`).
Each block
takes the mean of the pixels it covers, each pixel weighted by how much
of it the block covers, and the mean is taken in linear light, the light
the pixel stands for, not of its sRGB bytes (`pixels::area_mean`). The
difference shows on an edge: a block half black and half white is the
grey of half the light, byte 188, where the mean of the bytes, 128, is
much darker than the two look from a few steps away. A block at the
face's edge, partly outside it, takes the mean of its whole square, so
that it is the colour it would be on a face that held all of it. Blocks
of one colour are one tone, and the layout joins each tone's cells into
the fewest rectangles. Nothing is cut on the slant: a Pixels face is
cubes and rectangles only (`picture::pixelated`, and the test
`pixels_are_square_blocks_of_the_block_size_with_no_wedge`).

**Geometrize: the fit.** The picture is first redrawn as flat-colour
shapes by a Rust translation of geometrize-lib, Sam Twidale's library
after Michael Fogleman's Primitive
([core/src/canvas/geometrize.rs](../core/src/canvas/geometrize.rs), MIT;
see [THIRD-PARTY.md](../THIRD-PARTY.md)). The user asked for it with
geometrize.co.uk as the reference, saying that "stylizing instead of
simply blurring the bitmap would result in a more interesting cuts of
larger rectangle/triangle patches". The fit starts from a canvas of the
picture's mean colour and adds one shape at a time. For each shape,
each of 8 workers draws 51 random shapes, keeps the one that brings the
canvas nearest the picture, and changes it at random (moves a corner,
turns it, resizes it), keeping a change that brings the canvas nearer,
until 100 changes in a row have failed. This is hill climbing: it finds
a good shape, not the best one. The best shape of the 8 workers is
painted in the mean colour of the picture under it, if it brings the
canvas nearer the picture. Nearness is the root
mean square difference between the canvas and the picture over every
pixel. The shapes are opaque, so every place of the redrawn picture is
exactly one shape's colour. Detail $`d`$ on a face of $`A`$ cells asks
for

```math
n = 20 \cdot 1.25^{d} \cdot \frac{\sqrt{A}}{100}
```

shapes, rounded and held to 8 to 5,000 (`patches::shapes_for`): on a
face 100 by 100, 20 at Detail 0, 291 at 12, 711 at 16 and 1,730 at 20,
each step a quarter more. The count goes with the face's width (the
root of its area A). One count for every face made a face 34 across "a
busy mosaic" (the user, 2026-11-24); a count in proportion to the area
left that face about 40 shapes, too few for a detailed picture, so the
user chose to scale by width. At Detail 12 a face 34 across has about
100 shapes and one 200 across about 580. The picture is fitted
at 256 pixels on its longer side (`patches::FIT_LONG`), enough for a
face 128 across at two pixels a cell, and at the sizes the library's
random shapes are made for (up to 32 pixels across, moved up to 16 at a
change). Each worker's random numbers come from its own stream, seeded
from the seed, the shape's number and the worker's, so the shapes are
the same on any number of threads (`a_fit_is_the_same_on_any_threads_continued_or_cut_short`).
The fit is kept with the picture: a lower Detail takes its first shapes,
which are what a fit of that many would have found, and a higher one
continues it.

The **Shapes** setting chooses which of the library's six area shapes
are tried: rectangles along the grid, rotated rectangles, triangles,
ellipses, rotated ellipses and circles, alone, all six, or rotated
rectangles with triangles, the default. canvas101 compared them on
three pictures at Detail 12, by the structural similarity (SSIM, Wang
and others, 2004; it measures how alike two pictures are in brightness,
contrast and structure, 1 for the same) of a face 200 across against
its picture: triangles alone 0.608, rotated rectangles with triangles
0.601, rotated ellipses 0.589, rotated rectangles 0.572, ellipses
0.536, circles 0.517 and rectangles along the grid 0.470. The default
scores next to triangles alone and is the user's "rectangle/triangle
patches". The library's lines and curves are left out: a line a pixel
wide is narrower than a cell and has no area to make a patch of.

Thin lines, such as a stained-glass picture's lead, vanished at Detail
12 and below: a line lowers the difference from the picture less than a
shape that blocks in an area, so the search covered lines over. The
default mix therefore also tries thin bars (`geometrize::Shape::Bar`), a
rotated rectangle placed by its two ends, 1 to 4 pixels wide
(`BAR_WIDEST`, a cell or two on a face 100 to 200 across), set up and
changed as the library's shapes are, and kept or not by the same
search. They are tried from the 100th shape on (`BARS_FROM`): among a
fit's first shapes a bar is a wasted try, and on five pictures 34 across
at Detail 8 (about 15 shapes) bars from the first shape lowered the
likeness on four by 0.003 to 0.014. From the 100th shape they raised it
on faces 100 and 200 across by about 0.005, and the lead lines and
stems show as lines (brickloft-notes/canvas109/bars). Nothing is
traced: a bar is a shape the fit chose because it brings the canvas
nearer the picture.

Each shape is scored a row at a time (`geometrize::Sums`). An opaque
shape's colour is the mean of the picture under it, and the difference
it leaves is a sum of squares about that colour, so both come from the
running sums of the picture's channels and squares along each row, and
the difference it replaces from the running sum of the canvas's
difference along each row, worked out again for the rows a painted
shape covers. That is two lookups a scanline in place of a step a pixel,
in whole numbers, so the scores and the shapes are exactly the library's
(test `opaque_shapes_scored_by_rows_fit_as_scored_by_pixels`).

**Geometrize: patches on the cells.** The redrawn picture is then laid
on the face's cells by the user's method (2026-11-24): "apply a uniform
fine-grid to the 'patches' of colours which are various organic shapes,
and then find the concave/convex corners in fitting right-angled
triangles and then filling the rest in with rectangles with the colour
being the same as in that patch, a rectangle never crossing outside its
own colour patch so it splits when the colour changes"
([core/src/canvas/patches.rs](../core/src/canvas/patches.rs),
`patches::lay`). It goes in five steps.

1. A patch is a colour. Each patch is laid in the mean colour, in
   linear light, of the picture over the pixels where it shows in the
   redrawn picture (`patches::shown`), not in the colour the library
   gave its shapes, the mean of the picture's sRGB bytes under the
   whole of each shape when it was painted. That colour is darker than
   the picture mixes to from a few steps away wherever light and dark
   are averaged, as a pane and its lead are, and later shapes cover
   part of each shape, so what shows of it has another mean. On the
   eight test pictures at Detail 12, areas 8 cells square mixed in
   linear light were up to 0.036 darker in Oklab lightness in the
   shapes' own colours (0.02 is about the least difference seen), and
   within 0.004 either way in these. Patches shown in one colour are one
   patch, so no cut is laid between two shapes of one flat colour, which
   would show as ramps across a flat field.
2. Each shape is taken as exact geometry, the area its pixels cover, and
   not as a raster (`patches::Region`): a polygon is the hull of its
   corner pixels' squares, and an ellipse is an ellipse. An edge that is
   one pixel off level or upright over two or more pixels is made the
   single step its pixels show, since as a line it would slant half a
   pixel across a straight edge of the picture, a slope the fit never
   chose. Regions are half-open, their low edges in and their high
   edges out, so a point on the edge two shapes share belongs to the
   same one of them whichever is painted last.
3. Each cell is sampled 6 by 6 times (`patches::SAMPLES`) and belongs to
   the patch that covers most of its samples; of two that cover as many,
   the one whose colour the fit first painted later.
4. Each side of each cell is given the patch at its middle. A side whose
   patch is neither of its two cells' is crossing a sliver, a patch
   thinner than half a cell there, which a cut would lay as a lone wedge
   of it in a field of another. Such a side takes whichever of the two
   cells' patches is the nearer colour to the sliver's, so the sliver's
   place looks most like it; of two as near, the one whose colour the
   fit first painted later. The rule does not depend on which cell is below or to
   the left. Taking the lower or left cell's patch, as an earlier version
   did, laid a picture and its mirror image as different faces, so a
   symmetric picture came out lopsided
   (`a_mirrored_picture_lays_a_mirrored_face`).
5. The cells are cut on the slant by the rule the Cathedral's lead is
   laid by (`snap::patches`, see the module notes of
   [core/src/snap.rs](../core/src/snap.rs)). A cell whose lower and left
   sides are one patch's and whose upper and right sides are another's
   (or the same turned) is cut on its diagonal, a wedge of each colour.
   Where one patch's edge runs along a row or a column at one slope, the
   cells of the run are one stretched ramp of each patch, the two halves
   of the run's box, instead of a staircase of wedges. A cut is made
   only where the cell's own patch is one of its two. A cell where the
   edge comes in level at one end of the diagonal and leaves upright at
   the other is not cut: it is a patch's square corner, the corner of a
   rectangle along the grid, and cut it was a single bevelled wedge. It
   is left whole, of the patch on the far side of the corner where its
   two edges, already moved to the lattice in the cells beside it, meet
   (`Sides::square`, test `a_rectangle_along_the_axes_keeps_square_corners`).
   An edge that crosses both lines at an end, or one line at both ends
   (a step of a gentle or a steep slope), is cut as before; the
   Cathedral's lead is laid by `Snapped::of` and does not use this. The
   rest of each
   patch is joined into rectangles of its own colour, a colour at a
   time, so no rectangle crosses into another patch
   (`no_rectangle_crosses_a_patch`), and a sloped brick lies only where
   two patches meet (`triangles_lie_only_on_patch_boundaries`).

A sample that falls off the redrawn picture, as at the edge of a face
whose proportions differ from the picture's, takes the nearest sample on
it, so the picture's edge is drawn outwards; the shapes' outlines run on
past the picture where its pixels stop, and laid as they are they cut
the face's border row on the slant. Both halves of every cut are in the
pane's one layer, so the face is flush: an earlier version laid the
second ramp in the layer in front, and the user saw "single ramps,
often in a line, with gaps" (2026-11-24).

**A face smaller than its picture needs.** A picture with fine lines
needs more cells than a bold one to keep its shapes. The likeness of a
face's cells to the picture is measured by structural similarity (SSIM,
above), the mean over every 8 by 8 window of how alike two pictures are
in mean, contrast and structure, which falls when edges step and small
shapes vanish (`picture::likeness`). The least size across whose
likeness reaches 0.45 (`picture::FAITHFUL`, chosen by looking at the
eight test pictures at a range of sizes) is found by a binary search:
the range between 20 microbricks and the size at which a cell is one
pixel of the picture is halved again and again, keeping the half where
the likeness crosses 0.45 (`picture::least_across`). A smaller face is
built all the same, at its own coarser resolution; the panel and MCP
then say from what size it keeps all its shapes and which Radius gives
that (`canvas::picture_notice`). The size is kept for each picture and
proportion, so moving Detail never measures it again, and it is found on
a thread of its own, so it never holds up a build.

**Speed.** A Pixels face reads each block's part of the picture once.
On `single-rose-large.png` on a 16-thread desktop (brickloft-notes/canvas106,
the machine otherwise idle), a window 100 across with its Pixels face is
built in 0.06 to 0.11 s and one 200 across in 0.25 to 0.31 s, at any
Block size; most of that is the layout joining the bricks. A Geometrize
face spends most of its time in the fit. Each shape takes 8 hill climbs
of up to a few hundred tries each, every try scored a row at a time
(above), so the time grows with the number of shapes. The 8 climbs of a
step run at once on separate cores. On the same picture and machine,
idle (brickloft-notes/canvas109/timing), a fresh fit of 291 shapes took
1.1 to 1.4 s scored a pixel at a time and takes 0.2 s; a window 100
across at Detail 12 (210 shapes for its round face) is built in 0.2 to
0.3 s, where it took 1.5 s with 291, and one 200 across (877 shapes) in
0.8 to 1.0 s. canvas106's 2.3 s at 100 across was measured with the
machine loaded; idle, that build took 1.5 s, canvas101's figure. The fit
is made once for a picture and kept with it, so a lower Detail afterwards
is its first shapes again and costs only the laying, and the size check
and a change of Transparency never fit again.

#### What it costs

A hexagon dome of radius 60 is built in under a tenth of a second on 16
threads. It is 10,652 bricks, against the plain dome's 2,248, because the
sheet of glass at an angle to the grid is laid a cell at a time and its
cubes join into bricks only along the grid. Glazing keeps three bytes for each
cell of the form's box (its shape, its part, and its shape again once the
parts are split), and a form whose box is more than its limit of cells
(`Spec::most_cells`, 32 million unless the editor's **Most cells in one
form** says otherwise), the bound of the cell-by-cell fitter, is built
plain. Every place is decided
by the form's own distances at the middle of its cell, so a glazed form
is the same bricks on any number of threads and on any machine.

### 7.15 An arch's legs

An arch can stand on a pier under each foot that reaches the floor
(`spec/legs.rs`). The user settled the rules on 2026-11-18: the legs
always reach the floor, with no setting for their length; an impost is
a tick; a plinth has a height; and an uneven arch, one tilted off level,
has none. An arch whose feet are at different heights rises square to
the line through them and leans; one on a grid tilted off level would
have legs leaning with it, ending in a slope that bricks on that grid can
only make as steps. Both are refused, and the panel says why.

An arch built as a round tube has its tube's centre line run on straight
down from each standing foot to half a cell over the ground (the tube is
run on half a cell past its ends), so the leg is the same tube, fitted
with it and joined with no seam (`legs::tube_legs`). It has no plinth,
impost or column, which are laid as the flat band's.

**The ground.** `Legs::ground` is a height in the form's own cells, which
the core takes as it is. The editor keeps it at the floor the view draws
under the other forms: the lowest brick of any other form (a
landscape's being the foot of its edge), less the floor's gap; or the world's 0 where there is no
other form. The arch's own bricks are left out, or its feet would hold
the floor at their own height and the legs would have no length; so are
other arches on legs, each of which would otherwise hold the floor where
the other's legs end. An arch on legs holds the floor at its legs' foot,
with no gap under it, so that the floor is drawn where the legs end. When
a form under an arch already set down is moved, the arch's ground is set
again and it is built again behind the window.

**A plain pier** is part of the arch's flat outline (section 7.2): the
band's stroke gains a point under each foot, at the ground, and the band
is run on straight down. One outline, fitted once, means the pattern runs
from the pier into the arch with no seam, and nothing in the rule that a
pattern never reshapes a form is touched, since the pier is part of the
form. Where the curve leaves its foot at a slant, the band's end is cut
square to the curve, which leaves a notch on the outer side above the
pier; a rectangle the band's width runs from the pier up to where the
band's outer edge crosses the pier's outer side, found by stepping up
that side, and fills it.

**The report** (`report::analyse`) asks the plinths, imposts and columns
as well as the arch's outline, so that it draws the columns and does not
count their bricks as standing where the form has nothing; the user's
report of an arch on Tuscan columns had no column in its drawing.

**A column's axis** is under the middle of the foot across the arch and
of the band through its depth; where one of those is a cell's middle and
the other a lattice line (an arch 6 thick and 13 deep), it is moved half a
cell outward along the arch, each foot the same way, since only about an
axis of one kind both ways is a ring of cells its own image under a
quarter turn.

**A colonnade.** An arch deeper than its column is wide stands on a row
of columns through its depth under each foot (the user, 2026-11-21: "the
pillars run along the depth: one at each corner ... and more between them
as the depth grows"; `legs::column_axes`). The first and last are at the
corners, each shaft's face flush with the band's face at that end, so no
corner of the arch juts out past its column; the rest are evenly between.
The count is the whole number of gaps nearest the depth less a diameter
over 3.25 diameters (a shaft and Vitruvius's eustyle of 2.25 diameters of
clear space, the Pillar form's usual spacing), and one gap, two columns,
at the least; then fewer while the bases or capitals of two neighbours
would come within 2 cells of each other. Where even two cannot stand
apart (a depth under about two and a half diameters), the one column
stays, centred: two touching would read as one wide column with a seam.
Each axis is moved to the depth middle's kind of place (see the axis
above): the corner ones inward, so they stay within the depth, the others
to the nearest, and the second half of the row is the first's mirror
image, so the row is its own mirror image through the depth and the gaps
are within a cell of each other. The plinth and the impost run the whole
depth under and over the row, a stylobate and an architrave; a window on
a colonnade has the frame between each shaft and its opening's side, row
by row of cells, where a shaft stands.

**A column** stands in place of the pier: the band is cut level at the
springing, the same rectangle squares its end above, and a pillar of the
chosen order (section 7.16) as thick as the arch is thin either way runs
from the ground (or the plinth) to the springing (or the impost). Under 6
across a column would be a post, which the pier already is, so the pier
is built.

**Plinths and imposts** are wider than the band, so they are laid beside
the outline, in cells it does not hold, after the arch is measured. A
plinth is the Cube form's own box, a sixth of the arch's thickness wider
than the pier on every side, so it takes the arch's pattern on its sides
as a box does. An impost is a ring of whole cells round the pier just
under the springing, a quarter of the thickness tall and an eighth out;
on a column it is a block on the capital. Each is in whole cells, so its
volume is exact and is added to the arch's.

An arch at an angle to the grid stands on plain piers alone, boxes turned
to it and pushed up from the ground, fitted cell by cell with the arch. An
arch of hedge has its band run on down to the ground before the hedge is
grown over it. A filled arch fills down to the ground between its legs.

### 7.16 Pillars

A pillar (`pillar.rs`) is a stack of parts, each owning a slab of whole
cells in height: a plinth, the mouldings of a base, the shaft, the parts
of the capital, and a pedestal under it and an entablature over it. Since
no two slabs share a cell, the bricks need no joining, and each slab is
laid by the method that suits its shape.

| A slab of | How it is laid | Why |
|---|---|---|
| a round part: a shaft, a torus, a scotia, an echinus, a neck, a cushion | stacked rings: each layer a disc (a cushion's, a square cut by a disc) at the part's reach at the layer's middle, to the nearest whole cell, and layers alike one ring, pushed straight up by `fit_planar` | `fit_lathe` laid sloped rings and corner pieces, which on a thin or middling column stood out in points (the user's "jagged protrusions", 2026-11-19); about an axis on a cell's middle one way and a lattice line the other it could not lay them at all, and they were fitted cell by cell. A ring is the same cells at every height and differs from the next by a whole cell all round, so a moulding too small for a cell is not built |
| a box: a plinth, an abacus, a pilaster's shaft, a pedestal's die | its bricks exactly | |
| a fluted shaft, a clustered pier's shaft | its plan pushed straight up, fitted cell by cell | each column of cells is then one shape all the way up and joined into one upright brick; `fit_planar` follows one continuous outline and pays for every turn back, and a fluted outline came out an octagon with no flutes |
| a capital's leaves and scrolls | cell by cell, by `fit_volume`, then every brick standing alone in its layers taken out | a groove or a leaf's edge a cell from another part left single cells standing: nubs, no detail a player can read at that size |

A fluted shaft does not taper. Fitted cell by cell against its smooth
taper, the flutes' sides changed from ramps to cubes at a different height
in every column of cells, and the shaft was short bricks of every length,
which read as rough stone and not as flutes. Laid in steps of half a cell
in radius instead, the shaft was bands stacked up it, and the user found
their flutes out of line from one band to the next: "It should just be
one vertical segment" (2026-11-18). So the fluted part is one plan pushed
straight up, each flute one upright run of bricks from bottom to top. The
narrowing to the neck the capital starts from is all in the plain band
above the flutes, a sixteenth of a diameter tall: a hollow curve in, as
the classical apophyge is, so the capitals are as they were. A plain
round shaft is straight as well, and narrows to its neck in a fillet at
the top: tapered by `fit_lathe`, its long slow slope was rings of every
height with corner pieces standing out of them.

**Proportions.** Heights are in lower diameters: Tuscan 7 and Greek Doric
7 (Vitruvius IV.7.2 and IV.1.8), Roman Doric 8, Ionic 9 and Corinthian 10
(Vignola). The pier and the cushion column 6 and the clustered pier 8 are this design's. A base is
half a diameter tall, a Tuscan or Doric capital half, an Ionic one tall
enough for its scrolls to hang under the abacus, and a Corinthian one a
whole diameter (IV.1.11). Where base and capital would leave the shaft
less than a third of the height, both are cut down in proportion. A
pedestal is a third of the column and an entablature a quarter (Vignola).
A plain shaft narrows by a quarter (Tuscan) or a sixth from a third of
the way up; the swell of entasis is less than a cell at any size there is
and is left out.

**Flutes.** A Doric flute is the arc on its breadth that Vitruvius
draws, a fifth of the breadth deep, with sharp edges between; an Ionic or
Corinthian flute a half circle with a fillet a quarter of the spacing.
From 16 across a shaft has `4 floor(pi D / 16)` of them, as many as keep
them 4 cells apart in a multiple of 4, which keeps the shaft its own image
under quarter turns; from 32 the full 20 or 24.

**The capitals.** An Ionic scroll is a disc 0.22 diameters in
radius, its axis front to back, its eye 0.44 diameters out, joined to its
twin by the channel across the top, with a spiral groove a cell deep in
each face, its line and its gap each a cell: 1 turn at 12 across, 2 at 24
and 3 from 32. The Corinthian bell flares from the shaft's top; on it
stand two rows of eight leaves, the upper turned half a leaf, scalloped
bumps up to 17 across, with a midrib and lobed edges from 18 and tips
leaning out from 24; a small scroll on a stalk under each corner of the
abacus, whose sides are hollowed from 32, with a boss on each from 40.
Composite has Ionic-sized scrolls on the diagonals over an echinus. The
cushion is a box cut by a sphere centred on its top face that reaches
the shaft's circle at its foot.

**A colonnade** is one pillar laid once and copied along X by its pitch,
a whole number of cells (even for an even count, so that every axis is
where the middle one would be), at least as wide as the widest part. The
entablature is one beam swept round a rectangle the row's length.

**Measuring.** Each slab is measured as it is laid, against its own solid
in its own box: by the fitter that laid it where that fitter measures, a
box exactly, and a turned part against its section spun round. Measured
whole afterwards, as a pyramid is, every sample asked each slab where it
was, and measuring took five times as long as laying. A slab fitted cell
by cell is held to the mirror images its solid has (`spec::symmetrise`):
`fit_volume`'s passes after the cells are chosen left a clustered pier's
capital a cell different on one side.

**A pillar too thin for its order** is set to the order it is built as,
and the panel says why until its width or its order is changed (the
user, 2026-11-19: a fallback "must actually set the correct column type
it is on to avoid user confusion"); MCP tells it back as
`order_set_because`. The orders too wide for the width are greyed in the
list. An arch's column is set the same way, and to none (a plain pier)
under 6 across.

**Detail by size.** Under 6 across every order is a pier; Ionic and
Corinthian need 12 and are Tuscan below it; a clustered pier 12, a
cushion 8. The Solomonic (twisted) column was built and taken out: the
user found it "looks structurally unstable and not aesthetically
pleasing in voxel form" (2026-11-18).

## 8. Changing a form: mirror, turning, grids

Points could once be added to any form with Alt + click and dragged to
pull it out of shape, with the form round each point following by less
the further off it was. They were removed from every form but a patch of
grass, because they gave bad results on the sphere and on every other
form. On grass the same points are the touches of the brush that shapes
its ground (see the lawn in 7.10).

### Mirror

Mirroring along an axis about the plane $`x_k = c`$ keeps the form's low
side and replaces the high side with its mirror image. Here $`x_k`$ is the
coordinate along that axis, and $`c`$ is the middle of the form's points
along it. For a curve, this is done to the polyline: the part with
$`x_k \le c`$ is kept and followed by its reflection (`mirrored` in
`spec.rs`). For example, with the mirror at $`c = 10`$, a point of the
curve at $`x = 7`$ is kept and gains an image at $`x = 13`$, and a point
at $`x = 13`$ is dropped.

Because the mirror is applied to the curve before fitting, a lopsided arch
becomes a symmetric arch and is fitted as one. Other forms are not
reshaped by the mirror. Where a form is its own mirror image, its bricks
are held to that symmetry (section 11). A sphere or pyramid with points
added to it was once reshaped too, through its distance function; that
went when added points were removed from every form but grass.

### Flip and quarter turns

Flip and quarter turns act on the finished bricks, not on the form. Flipping
along an axis reflects each brick's position and swaps the bits of its
corner mask along that axis, which is the reordering of switches from
section 2. This is from `build_at` in `spec.rs`:

```rust
            b.min[k] = twice as i32 - b.min[k] - b.ext[k];
            // each corner of the box changes ends along this axis
            b.mask = (0..8u8).fold(0u8, |m, c| m | (b.mask >> c & 1) << (c ^ (1 << k)));
```

`c ^ (1 << k)` is corner `c` with its coordinate along axis `k` changed from
0 to 1 or back. A quarter turn reorders each brick's position, size and
corner mask about a lattice point at the middle of the form (`Turn` in
`spec.rs`). The form is therefore the same bricks whichever way it faces,
and forms that can only be fitted upright, such as a pyramid or a spun
profile, can lie on their sides.

### Grids at an angle

The game keeps bricks on grids, and a grid other than the world's can stand
at any angle. Each form carries a grid number, a rotation $`q`$ and a
translation $`t`$, shared by every form on that grid. The rotation is
stored as a quaternion, which is four numbers that together describe one
turn in space. A point
$`p`$ of a form is shown at

```math
p_{\text{world}} = t + R(q)\,p
```

where $`R(q)`$ means "turned by $`q`$". The point is turned with its grid,
then moved to where the grid is. In the editor this is `out_of_grid` in
[editor/src/state.rs](../editor/src/state.rs):

```rust
/// Where a point of a form's grid is in the world: turned by the grid's
/// angle, then moved to where the grid is.
pub fn out_of_grid(spec: &Spec, p: DVec3) -> DVec3 {
    DVec3::from_array(spec.grid_at) + turned_way(spec.grid, p, false)
}
```

<img src="images/grids.png" width="700" alt="Two rings on grids at different angles passing through each other, with the red, green and blue rings that turn the grid being edited">

Nothing in the fitting reads these values. A form on a tilted grid is
fitted exactly as if it were level, which is why it stays as smooth as it
was. The rotation only decides where the finished bricks are drawn and how
they are written to the copied file. In the file, a tilted grid becomes a
frozen grid of its own holding all its forms
([editor/src/brz.rs](../editor/src/brz.rs)).

Turning a grid with one of its rings combines $`q`$ with a turn about that
ring's axis, in whole degrees, and adjusts $`t`$ so that the middle of
everything on the grid stays where it is.

### Forms joined on purpose

Forms on one grid are normally kept clear of each other. A form dragged
with Ctrl held is moved into the others instead and marked as joined
(`merge` in [editor/src/state.rs](../editor/src/state.rs)). The mark is the
form's **blend**, a length kept in its settings (`Spec::blend`), so undo, a
save and the clipboard all keep it. Joined forms overlap, and the game
refuses a brick whose box overlaps another's, so the overlap has to be
resolved before the bricks are drawn, copied or saved. That is done by
`union` in [core/src/blend.rs](../core/src/blend.rs), which the editor calls
with every form in the workspace when it gathers their bricks
(`State::painted`).

Each form is still fitted by itself first, by the fitter that suits it. A
join then does two things. Where the forms' surfaces meet, it fits the two
as one solid with fresh bricks. Everywhere else each form keeps its own
bricks, because a sphere or a flat outline laid out by its own fitter is
smoother than anything fitted cell by cell, and only one of two overlapping
blocks has to give way.

#### The joined solid

A form is a distance function (section 5), negative inside. The union of two
solids is the smaller of their two distances at each place. A smooth union
replaces "the smaller" with a
[smooth minimum](https://iquilezles.org/articles/smin/), which dips below
both distances where they are nearly equal. For distances $`a`$ and $`b`$
and a blend $`k`$,

```math
h = \max\left(k - \lvert a - b\rvert,\ 0\right), \qquad \mathrm{smin}(a, b) = \min(a, b) - \frac{h^2}{4k}
```

Where the two distances differ by $`k`$ or more, $`h`$ is zero and the
result is the plain union. Where they are equal it is lower by $`k / 4`$,
which fills the crease with a fillet. The fillet leaves each form's surface
where the other form is $`k`$ away, so the blend is how far the rounding
reaches along each form, in microbricks. A blend of 0 is the plain union
with a sharp crease.

That alone adds material wherever the two distances are close, whatever
the angle between the surfaces. Two cubes side by side with their tops and
fronts level got a ridge of wedges along the seam, up to $`k / 4`$ proud of
both faces. So the fillet is scaled by how sharply the two surfaces meet:

```math
\mathrm{smin}(a, b) = \min(a, b) - w\,\frac{h^2}{4k}, \qquad w = s(1 - \cos\varphi), \qquad s(t) = 3t^2 - 2t^3 \text{ on } [0, 1]
```

$`\varphi`$ is the angle between the two surfaces' normals. Where the faces
lie in one plane, $`w = 0`$ and the join is the plain union, brick for
brick. Where they meet at 90° or more, $`w = 1`$ and the fillet is whole.
The smoothstep $`s`$ brings it in with no crease of its own. At 45° it is a
fifth of the fillet, about the depth of a round fillet of radius $`k`$
there.

The angle is measured at the crease, not at the place asked about
([core/src/blend/crease.rs](../core/src/blend/crease.rs)). Just
outside a box's edge the box's distance is measured to the edge, or to the
plane of a side buried in the other box, so the normals there differ by
90° where the faces that show are level. The place is therefore moved to
where the two distances are equal, by one step of Newton's method along
the difference of their normals, and the plain union is compared a
quarter of a cell either side of it. In a crease the union bends there:
for two planes whose normals are $`\varphi`$ apart, its second difference
at a spacing $`d`$ is $`-2d\sin(\varphi/2)`$, and
$`1 - \cos\varphi = 2\sin^2(\varphi/2)`$. Where the faces are level it
does not bend, edges or no. Each form's normal is found from its distance
at the four corners of a small tetrahedron. All of this is asked only
where some fillet may reach, at the corners of the cells the surface
crosses, and is worked out between the corners for the samples inside a
cell, as a form's own distance is.

| Way | Ridge left at a level seam, blend 4 | Fillet at a crease of 90° |
|---|---|---|
| The smooth minimum alone | 0.98 cells | whole |
| The angle between the normals where asked | 0.45 (a Euclidean edge), 0.95 (a box's top) | whole |
| The same at the place the distances are equal | 0.1, 0.2 | whole |
| How the union bends at that place (used) | none | whole |

These were measured on a model of the seam in two dimensions before the
change was made. A round union of a fixed radius was the other way looked
at, and set aside: it fills wherever both distances are under the radius,
and lifts a level seam just the same.

The blend between two forms is the larger of their two, since either may be
the one that was moved. With more than two forms in one join, each form's
distance is lowered by the largest of its fillets with the others, and the
least of the results is taken. The usual way, folding the smooth minimum
over the forms one after another, gives a solid that depends on the order
of the forms, and the editor reorders its list whenever another form is
chosen to edit.

The blend stops at 6. A form's distance is exact only out to 8 cells from
its surface and is reported as "far" beyond (`FAR_MARGIN` in
[core/src/sdf.rs](../core/src/sdf.rs)). The fillet's
surface lies where the further form is at most $`1.25k`$ away, which is 7.5
cells at a blend of 6. A larger blend would have its rim cut short wherever
a curve's distance gave out.

Raising that margin to 16 cells, which a blend of 12 needs, was measured
and left out, because every curve pays for it whether it is joined or not.
A curve's distance is found by looking through the pieces of its path
filed near the place asked about, and a wider margin files each piece in
more places, so there are more to look through at every one.

| Form | Built, margin 8 | Built, margin 16 | One distance, margin 8 | One distance, margin 16 |
|---|---|---|---|---|
| a round tube along a spline of 14 points | 48 ms | 373 ms | 117 ns | 580 ns |
| a ring of radius 40 | 19 ms | 35 ms | 53 ns | 118 ns |
| an arch 60 wide | 4.6 ms | 6.8 ms | 62 ns | 116 ns |
| an arch askew to the grid | 13 ms | 22 ms | 74 ns | 125 ns |

#### Taking a form away

A joined form marked to be cut out (`Spec::carve`) is subtracted from the
forms it is joined to, where an unmarked one is added: a window through a
wall, a hole through a sphere. The solid left of $`a`$ once $`b`$ is taken
out of it is where $`a`$ is inside and $`b`$ is outside, which is the
larger of $`a`$ and $`-b`$. Its smooth form is the smooth minimum turned
over, and rounds the rim of the hole as a fillet rounds a crease:

```math
\mathrm{smax}(a, -b) = -\mathrm{smin}(-a, b) = \max(a, -b) + w\,\frac{h^2}{4k}, \qquad h = \max\left(k - \lvert a + b\rvert,\ 0\right)
```

The share $`w`$ is the same as a join's, taken between $`-a`$ and $`b`$.
Without it, a form taken away whose face lay on a face of the other cut a
groove $`k / 4`$ deep along it, the mirror of a join's ridge.

Three things differ from a form that adds.

| What differs | Why |
|---|---|
| None of the form's own bricks are built. The editor draws them as red glass. | The form is a hole. With nothing drawn there would be nothing to see of it or take hold of. |
| The zone follows the whole wall of the hole, however deep inside the other form it runs. | A joined form's surface inside another is buried, but a hole's wall shows. The wall is fitted cell by cell, because the hollow side of a sloped brick is not a brick: the game takes a brick's box whole. |
| It is taken out of every form of the join, joined or not, and the rounding of the rim is its own blend alone. | The rim of a window is rounded as the window says, whatever the wall was joined with. |

Clear of the zone, where whole blocks of the two forms overlap, the other
forms give up the room they share with the cutting form's bricks exactly as
a joined form gives way ("What is still cut" below). The cutting form's
bricks are dropped only after that.

#### The zone

The joined solid differs from the two forms fitted separately only near
where their surfaces meet. The cells there are the **zone**, and only the
zone is fitted afresh. A cell is in it if, at its middle, the two forms'
distances $`a`$ and $`b`$ satisfy three conditions:

| Condition | What it says |
|---|---|
| $`\lvert a - b\rvert < \max(2,\ k - \sqrt{0.4k} + 1.74)`$ | the two surfaces are near one another: near enough for each form's own sloped bricks to overlap the other's, or for a fillet at least a tenth of a cell thick somewhere in the cell |
| $`\min(a, b) > -2.5`$ | the cell is not deep inside either form |
| $`\mathrm{smin}(a, b) < 1`$ | the joined solid's surface is no more than a cell away |

The first bound drops the thin rim of a fillet. A fillet thins to nothing
at its edge, and its last tenth of a cell is less than a brick can show, so
the forms keep their own bricks there and the zone at a blend of 6 is a
third narrower. Blocks of 4 by 4 by 4 cells are tested first by their
middles and passed over whole where no cell in them can meet the bounds,
since a distance changes by at most 1 from one cell to the next.

A box round the seam was the alternative. It needs no test for each cell,
but the seam of a sphere sunk into a floor is a ring, and a box round a
ring takes in the whole disc inside it and refits surface that has not
changed.

For a hole, with $`a`$ the form it is in and $`b`$ the form taken away, the
bounds are one-sided, because the hole's wall runs as deep into $`a`$ as
the hole does.

| Condition | What it says |
|---|---|
| $`-b > a - \max(2,\ k - \sqrt{0.4k} + 1.74)`$ | the hole matters here: its inside is the nearer of the two surfaces, or near enough to it |
| $`\max(a, -b) < 1`$ | what is left is no more than a cell away, by the plain measure and not the rounded one, so that a rim rounded by a large blend is all in the zone |
| $`\mathrm{smax}(a, -b) > -1.5`$ | the cell is not deep inside what is left |

The zone is fitted by the volume fitter's method (section 7): the best
brick for each cell, tetrahedra with fewer than two backed faces removed,
ramps stretched where that fits closer, and ramps joined along their
ridges. Two passes are added to it, which the next two sections describe.
One step is done differently, because it was most of a join's
time. The volume fitter asks the solid for its distance at each of a
cell's 64 samples. Here each form's distance is asked at the cell's eight
corners, once for all the cells that share a corner, and worked out at the
samples
[between the corners](https://en.wikipedia.org/wiki/Trilinear_interpolation).
The forms are then combined exactly at every sample, so the crease of the
join stays sharp. A form whose own distance is not smooth across a cell (an
edge of its own crosses it) is detected by comparing three true values in
the cell with what the corners give, and is asked at every sample there as
before.

#### Evening out the seam

The best brick for a cell is the one that disagrees least with the solid
inside that cell, and takes no account of the cells beside it. On a
surface that slopes gently, or runs askew to all three axes, the best brick
changes from cell to cell: a ramp, nothing, a ramp, a tetrahedron. Each is
right by volume and together they are a row of teeth. What shows is the
upright sides of the teeth, which are faces of bricks standing where the
solid has no face.

So each cell is chosen a second time, by a cost with two parts
(`even_out` in [core/src/blend/even.rs](../core/src/blend/even.rs)):

```math
\text{cost} = \text{disagreement in the cell} + \lambda \cdot \text{steps on the cell's six faces}
```

A step is counted on the face between two cells: the part of the face that
one cell's brick comes up to and the other's does not. Bricks that follow a
sloping surface exactly have none, because both come up to the same part
of the face they share. A tooth has three. A step is not counted where the
solid has one itself, which is where its surface lies flat in the face, so
the top of a cube is not pulled away from the plane it lies in. With
disagreement in sixty-fourths of a cell and steps in sixteenths of a face,
$`\lambda`$ is 1.

One cell's choice depends on its neighbours' bricks, so the choice is
repeated until nothing changes
([iterated conditional modes](https://en.wikipedia.org/wiki/Iterated_conditional_modes)).
The cells are taken as the two colours of a chessboard in turn. A cell's
six neighbours are all of the other colour, so the cells of one colour can
be chosen in any order, or on any number of threads, with the same result,
and each choice lowers the total cost, so the passes end. Choosing every
cell at once was the alternative. Two neighbours can then each change to
suit the other as it was, and change back on the next pass.

#### Stretched bricks in the seam

A unit ramp, tetrahedron or cut cube slopes at 45 degrees and at no other
angle. The game stretches a brick along each axis separately, and a
stretched brick slopes at whatever its three lengths make: a tetrahedron 4
by 2 by 1 cells rises 1 in 4 one way and 1 in 2 the other. A sphere's own
fitter lays its facets out from the sphere's centre with such bricks. A
fillet has no centre, so its layout is taken from the solid, one cell at a
time (`stretch` in
[core/src/blend/stretch.rs](../core/src/blend/stretch.rs)).

Where the surface crosses a cell, the change in the solid's distance across
the cell is the surface's slope there, its gradient $`(g_x, g_y, g_z)`$. A
stretched brick lies along a surface of that slope when its lengths are in
the inverse proportions of the gradient's parts:

```math
l_x : l_y : l_z = \frac{1}{\lvert g_x\rvert} : \frac{1}{\lvert g_y\rvert} : \frac{1}{\lvert g_z\rvert}
```

A part of the gradient too small for any length up to 6 cells to match
counts as none. With one such part the brick is a ramp, level along that
axis. With none it is a tetrahedron or a cut cube, whichever fits. Each
brick is tried at up to five sizes, in the one place where the cell is the
first that its sloped face crosses. It is kept as a candidate only if it
disagrees with the solid less than the unit bricks in its box do, so the
join never gets further from the solid. Candidates are taken largest saving
first, and no two overlap. The volume fitter's ramps stretched one way are
then tried over what is left, since they are tried in every place and
find runs the gradient at one cell does not.

Trying every stretched brick in every position needs no gradient, and was
set aside as a thousand times the work for the same bricks: a brick that
does not lie along the gradient cannot fit.

The two passes were measured on nine joins: a sphere on a cube, a sphere in
a sphere and a sphere cut out of a cube, each at blends of 0, 2 and 6. The
figures are sums over the nine, within the blend's reach of the seam
(`seam` in [core/src/blend/tests.rs](../core/src/blend/tests.rs)).

| | Disagreement with the solid, cells | Steps, cell faces | Unit sloped bricks | Of those, standing alone |
|---|---|---|---|---|
| before | 515 | 2,173 | 1,634 | 45 |
| evened out only | 514 | 1,876 | 1,738 | 6 |
| stretched only | 473 | 1,969 | 1,104 | 15 |
| both | 466 | 1,818 | 1,136 | 1 |

Together they take a tenth off the disagreement, a sixth off the steps and
nearly a third off the unit sloped bricks, and leave one tooth standing
alone where there were 45. The seam is still rougher than a sphere's own
facets, and "Where it falls short" below says why.

#### Brick size

Forms built at one brick size larger than a microbrick, and standing a
whole number of bricks of that size apart, are joined at that size: every
brick the join fits is a multiple of it. The whole join is done on a
lattice that many cells coarse (`common_size` in
[core/src/blend.rs](../core/src/blend.rs)). A form's bricks and place are
divided by the size on the way in, its distance is asked at a place
multiplied by the size and then divided by it, the blend is divided by it,
and the fitted bricks are multiplied by it on the way out. A solid measured
in a larger unit is the same solid, so nothing in between changes. Forms of
different sizes, or of one size out of step, share no lattice coarser than
the cells', and are joined at single microbricks: sound, with a band of
fine bricks round the seam.

#### The seam

The zone's bricks and the forms' own must meet with no gap and no shared
room. Three rules see to it.

| Rule | Why |
|---|---|
| Every form in the join gives up the cells of the zone. A block is cut down to the cells outside it. | The zone is whole cells of the lattice the forms share, so what is left of a block and what the zone puts beside it share a face exactly. |
| A sloped brick that lies partly in the zone is swallowed: the zone grows to take all of it, or whole slices of it along the one axis a ramp is the same all the way along. This repeats until no sloped brick lies across the zone's edge. | A slope cannot be cut across. Left out instead, as it was before the zone existed, it was a notch a cell or two deep all round the seam. |
| A cell of the zone that is fitted as a whole cube, where one of the forms already had a block, goes back to that block. | The block is then not cut there. Two cubes joined have no zone left at all and are cut into a few blocks, as before. |

At the zone's edge the joined solid is the nearer form alone, to within the
tenth of a cell that the first bound allows. What meets there is two fits
of one solid, the form's own and the cell by cell one, and they agree to
within a sliver. The same holds round a point added to a sphere ("Added
points" above), which keeps the sphere's own bricks in the same way.

Each brick of the zone belongs to the form whose own distance is the least
at the brick's middle, and is coloured as that form's bricks are.

#### What is still cut

Deep inside, blocks of one form overlap blocks of another, and one of them
gives way: a block is cut down to the cells that share no room, and a
sloped brick that shares any is left out, which inside the other form is
not seen. Forms that are not joined give way to nobody but a form that is
cut out, which every form on its grid gives way to. Joined forms give
way to those that are not and to one another in an order fixed by where
they stand, so the result is the same whichever form is being edited.

Three kinds of form are joined by this cutting alone, with no zone and no
effect from the blend.

| Form | Why it is not fitted as one with the others |
|---|---|
| a form standing an odd unit (half a microbrick) off the other along any axis | Its cells straddle the other's, and no brick is half a microbrick wide to fill the difference, so no set of bricks can meet both forms' own without a gap or an overlap. |
| a form laid as a pattern (a mosaic, stepping stones) | Its bricks are not its distance function: refitting it would fill the gaps between its stones and lose its colours. |
| a plant | Its bricks are leaves and branches coloured one by one, for the same reason. |

The first of these no longer arises from the editor. Whoever places a
joined form moves it by half a microbrick along each axis it is off on
(`settled` in [core/src/blend.rs](../core/src/blend.rs)): a drag with Ctrl
goes a whole microbrick at a time, and a join made any other way (by
Claude, by pasting, from an older save) is settled when the workspace is
next built, with a note over the view. Half a microbrick is less than can
be placed by eye, and the alternative, a lattice twice as fine, needs a
brick half a microbrick across, which the game does not have. A form is
lined up with the form it shares most room with, so one joined to two
forms that are themselves half a microbrick apart still lines up with one
only, and is cut where it meets the other. Two forms of one brick size are
settled to whole bricks of that size in the same way.

Forms on different grids are never joined: grids pass through one another.

#### How long it takes, and why not on the graphics card

A join is put together again whenever one of its forms, its place or its
blend changes, which while a form is dragged is every frame. Measured on a
desktop with 16 logical cores as the least of many runs, while other
programs were building on it, so the figures are a little high:

| Join | Blend 0 | Blend 2 | Blend 6 |
|---|---|---|---|
| a sphere of radius 20 in a cube 17 a side, one thread | 5.1 ms | 6.5 ms | 13.0 ms |
| the same, all cores | 5.5 ms | 5.5 ms | 10.8 ms |
| two spheres of radius 20, one thread | 10.9 ms | 13.7 ms | 17.5 ms |
| the same, all cores | 9.6 ms | 10.8 ms | 13.4 ms |

Evening out the seam and laying stretched bricks are 1 to 4 ms of each
figure. With both switched off in the same run, the same joins took 3.9,
5.1 and 10.1 ms, and 8.1, 9.4 and 15.9 ms, on one thread.

Testing the blocks, sampling the zone's cells and measuring the stretched
bricks are shared among threads
(see [performance.md](performance.md), "Threads"), and the bricks are the
same on any number of them. The editor keeps the last join and reuses it
when only a colour or a pick has changed.

Doing the sampling on the graphics card was considered and set aside.
Choosing a brick for each cell is a small part of the work. Removing
spikes, stretching ramps and merging bricks all branch and depend on the
order things are taken in, so they would stay on the processor, with the
samples read back from the card on every change. Graphics cards also round
differently from one another, so two machines could get different bricks
from the same forms, and saves, reports and tests rely on a build being the
same everywhere. And the editor draws through WebGL2, which has no compute
shaders, while the fitting library runs with no graphics at all for its
tests and tools, so a processor path would have to exist and match exactly
in any case.

#### Where it falls short

The seam is still rougher than a sphere's or a turned form's own layout,
and the band of refitted bricks shows against them. The measure that says
why is the same two figures for a sphere alone, counted for each cell of
its surface.

| A sphere of radius 20 | Disagreement, cells | Steps, cell faces |
|---|---|---|
| its own fitter | 0.18 | 0.08 |
| fitted cell by cell | 0.11 | 0.40 |

A sphere's own facets are further from the sphere than a cell by cell fit
is, and have a fifth of its steps. They are smooth because they meet edge
to edge, and they are placed to do that at the cost of closeness. A join's
bricks are each chosen for closeness, one at a time, and two of them of
different slopes do not meet along an edge. Three ways of trading closeness
for smoothness without a layout were tried on the nine joins above, and
none lowered the steps.

| Tried | What happened |
|---|---|
| a stretched brick allowed to disagree a little more than the unit bricks it replaces | more bricks were laid, and both the disagreement and the steps rose, by 3 to 40% as the allowance grew |
| a larger weight on steps when evening out | at 2 and 4 the steps fell 2 to 5% more and the disagreement rose 1 to 4% |
| each cell given the brick whose corners are the corners the solid holds, which meet face to face by construction | a gentle slope becomes terraces, whose flat treads are steps of another kind: no fewer in all |

What a smooth seam needs is a layout: the bricks of a patch of surface
chosen together so that neighbours share edges, as a sphere's are. For a
surface that is a height above a plane over the patch, corner heights
snapped to whole cells on a grid of rectangles would give one: a
tetrahedron, a cut cube, a ramp, a hip or an inner corner covers a
rectangle whose corners differ by at most one layer, unless two opposite
corners are the high ones. It is not built, and that much of it is
reasoning and not measurement
([future-work.md](future-work.md), "Blending forms into one").

Two smaller shortfalls remain. The band is wider than the seam wherever a
form's own bricks are large, since a sloped brick the zone touches is
swallowed whole. Cutting such a brick into the shorter bricks of the same
slope was built and measured, and taken out again: only a brick whose
lengths share a factor can be cut (none of a sphere of radius 12, 45% of
one of radius 20), and on two spheres of radius 20 it left 4.6% fewer cells
to refit, for more bricks and five teeth where there was one. And a hole's
wall is fitted cell by cell all the way through, so a round hole is
rougher inside than the form that made it is outside.

A joined form is not pushed clear when a form it sits in is reshaped, and
moving it without Ctrl sets it clear again.

## 9. Closest fit

Every form is fitted as closely as its bricks can follow it, whatever
that costs in bricks. The editor once let a player trade closeness for a
lower count: **Simplify** put a price on each brick, and a **Brick
budget** chose larger bricks for a large form. The user removed both on
2026-11-21: "Do not sacrifice geometric fidelity for sake of lower brick
count. It's unnecessary. Brickadia and our own renderer already implement
optimizations to make it so." The reasoning is kept beside the code, in
a comment in [core/src/spec.rs](../core/src/spec.rs) that begins "Every
form is fitted as closely as its bricks can follow it".

### No price on a brick

Each fitter takes the closest fit it can find. An outline (7.2), and each
section of a form spun about an axis (7.6), is fitted with the corner
cost $`\lambda`$ alone, a tenth of a cell of area (`CORNER` in
[core/src/fit_planar.rs](../core/src/fit_planar.rs)). That is not a price
on bricks. A step is two corners where a slope is one, so $`\lambda`$
only decides between a slope and a step that fit about as well: the step
wins when it is closer by more than a tenth of a cell. A mesh (7.13) lays
a stretched piece only where it stands no further from the mesh than the
unit pieces it replaces.

Simplify was added to $`\lambda`$, in cells of area, so that several
short sides gave way to one long side wherever that cost less
disagreement than the corners it saved. Most forms started with it at
0.25. On a mesh it priced a brick in microbricks of disagreement, and at
0.25 it took about a third off the brick count and nearly doubled the
discrepancy (the table in 7.13).

Volumes never had a price. One was tried and removed. A tetrahedron or
cut cube corrects at most a sixth of a cell, so any price large enough to
matter stripped every tetrahedron and cut cube and left a pit wherever
three slopes meet. In the plane, a price swapped several short triangles
for one long one and the outline stayed continuous; on a surface made of
one-cell bricks there is nothing longer to swap to.

### Brick length

A brick may be 4,000 microbricks long along any side (`bricks::MOST`):
800 studs, 8,000 game units. That is the game's own limit, the same for
every microbrick shape on every axis (micro brick, wedge, every corner
and half corner) and for the studded brick; the user built a brick that
long in the game. The studded ramps and corners, the pole and the
rounded microbricks state no limit of their own, and are held to the
same; the game's arch is the one brick known to be shorter (80 along
each side), and no fitter lays it. A **Longest brick**
setting held every brick to 80 by default until the user removed it on
2026-11-21. `Spec::max_ext` is that limit in a form's own cells, fewer
at a larger brick size, and is no longer a setting.

A longer brick changes no shape where it only joins alike cells: boxes
of whole cells (`fit_volume::merge` and the outline and column fitters'
runs through a band's depth), and ramps end to end along their prism
axis. Those all take the game's limit now. A limit that says which
slopes may be tried is another matter: a piece that reaches further lays
a gentler slope, and so moves the surface. The user's rule for the change
was "the same occupied shape, cell for cell and piece for piece of each
sloped surface, made of fewer bricks". The one such limit that was the
Longest brick, `spec::REACH`, the user then asked to lift to the game's
limit too, for the closer fit of gentle slopes; the others keep what
they were:

| Limit | Where | What it bounds | Kept, and why |
|---|---|---|---|
| `spec::REACH`, 4,000 microbricks (80 until 2026-11-21) | `fit_planar` (outlines, turned profiles, columns, mazes, patterns), `fit_pyramid`, `mesh::guided` | how far one sloped piece of an outline, or one level of a pyramid's slope, or a mesh's ramp at a larger brick size, may reach | Lifted to the game's limit at the user's asking: a band rising one cell in a hundred, laid in steps and slopes of 80 before, is now long ramps that follow it, 24.2 cells cubed off its form where it was 112.7, and 132 cells disagreeing with it where 430 did (`core/tests/reach.rs`). No other form held by the tests changed shape, and none fits worse. A solid pyramid whose levels all meet its slopes on whole cells is four flat slopes however many levels it has, and is laid in as few as the game's limit allows: a pyramid 240 across, 29 bricks, is 9. |
| `LONGEST`, 6 cells | `blend::stretch` | the stretched ramps, tetrahedra and cut cubes tried on a join's slopes | Kept: a longer one is a gentler slope. The ramps it lays are joined along their level axis up to the game's limit. |
| `MAX_STRETCH`, 6 cells | `fit_volume::stretch_ramps` | a ramp stretched across its slope | Kept, for the same reason; the ramps are joined along their prism axis up to the game's limit. |
| `LONGEST_RAMP` 12, `LONGEST_CORNER` 6 cells | `mesh::guided`, `mesh::regions` | the rise and run of a mesh's stretched ramps and corner pieces | Kept, for the same reason; joined along the prism axis up to the game's limit. |
| `MOST_LONG`, 4 studs | `grass::plated` | a plated landscape's ramp | Kept: a longer ramp is a gentler slope, and a choice made for how the ground looks. |

The proof that no shape moved is `occupied`: it turns a brick list into
the part of each cell it fills, exactly, in whole numbers (a whole cell,
a convex piece by its corners, or for an inner corner the cell less one).
A ramp stretched along its axis and the one-cell ramps it replaces give
the same cells; a surface moved by any amount does not. The pinned
builds, the furniture and the representative forms keep the cells
465de9a built (`core/tests/pinned.rs`, `pinned_furniture.rs`,
`same_shape.rs`), in no more bricks; the gentle spline alone was
re-pinned, for the reach the user lifted.

Last, every fitted build's alike neighbours are joined whichever fitter
laid them (`fit_volume::join`): two bricks of the same shape, the same
way round and the same colour number, side by side along an axis the
shape is the same all along (any axis for a box, the prism axis for a
ramp), with the same face where they meet. Every other shape narrows
along every axis, so no other pair can be one brick. A placed brick is
never joined: those are the bricks someone chose. Nor is a landscape's: it is laid tile by tile and kept between
builds, so that a touch of the brush lays again only the tiles it
reaches, and a brick joined across two tiles would tie them. A run
becomes the brick of it laid first, so a flipped form, which is its
bricks mirrored one by one, keeps the same bricks in the same order.
A run longer than the game's longest brick (4,000) is cut alike from
both ends (`join::split_run`): the most bricks from each end that fit,
then the same of what is left, and where the two would overlap, in two
at its middle or in three about the brick the middle falls in. Cut from
one end, a run of 4,500 was 4,000 and 500 and its mirror image 500 and
4,000; now both are 2,250 and 2,250. A run whose middle part is odd
takes a brick more than cutting from one end would (12,345: five, not
four), a price only runs over 4,000 cells pay.
The lawn prints hold each lawn's cells beside its bricks
(`the_held_lawns_fill_the_room_they_did` in `grass/tests.rs`).

Ramps that run on, two ramps end to end along their own slope, are one
longer ramp of the same slope where the box under the upper one is wholly
boxes of their colour and the box over the lower one is empty
(`fit_volume::join::run_on`, on since 2026-11-21). The solid is the same
cell for cell (`core/tests/same_shape.rs`). Measured on the forms of
`same_shape.rs`: the sphere r30 shell 1,637 to 1,517 bricks, r80 shell
8,553 to 8,241, r80 filled 2,785 to 2,745, the dome 1,304 to 1,248, the
turned bell 1,778 to 1,754, the arch of span 240 166 to 160, the maze
1,361 to 1,347, the pillar 1,044 to 1,036, the oak six times its size
317,332 to 315,949.

Two things follow from a ramp being several ramps' worth:

- Measuring (`report::measure`) counts the middle half of the samples on
  a brick's sloped face as inside, and the one ramp's middle half is not
  its ramps' halves. A form whose figures are what measuring finds (a
  turned form, a sphere, a pyramid) has them moved by what measuring the
  joined ramps finds otherwise, cell by cell over the ramps the join made
  (`report::rejoined`), so the figures are still those of its bricks:
  the bell's error moved by 1.75 cells cubed of 938.9, the solid the same.
  A patterned form's figures are those of its plain copy (section 7.9),
  which is joined beside it and moved the same way, so a pattern still
  measures as the plain form does.
- A blend or stripes colour a sloped brick where its middle is. A joined
  ramp keeps where its ramps met (`Built::seams`), and the paint cuts it
  there again wherever its ramps would not all have been its one colour
  (`Paint::run_on` in `editor/src/paint.rs`), so no ramp runs on across
  a change of colour and every colour is what it was (the user,
  2026-11-21). The build is not made again when the paint changes. A
  seam is a place along the ramp's first axis across, and a turn may make
  that its second, so a turned build carries each seam as the point of
  the slope there, turned (`fit_volume::slope_point`, `spec::try_build`).
- A piece of furniture names the bricks that carry a light by their
  place in its model's list (`furniture::Model::lamps`). The join makes
  each brick a union of whole laid bricks in another order, so the lamps
  are found by place: a light is a lamp whose box holds a lamp of the
  model where the build put it (`spec::placed`, `editor/src/brz.rs`).

### Brick size

A form fitted at brick size $`g`$ is shrunk by $`g`$, fitted, and its
bricks scaled back up, so every brick is a multiple of $`g`$ cells
(`build_at` in `spec.rs`). A sphere of radius 50 at brick size 2 is
fitted as a sphere of radius 25, and every brick is then doubled. A
surface takes about $`1/g^2`$ as many bricks, because each brick covers
$`g \times g`$ times as much of it, and it is followed $`g`$ times as
coarsely.

<img src="images/brick-size.png" width="700" alt="The same sphere at brick size 1, on the left, and at brick size 4, on the right, where it has a few large facets">

A sphere of radius 28 at brick size 1 and at brick size 4.

Every form is therefore fitted at brick size 1, the closest fit. A larger
size is used only when size 1 is refused: at 1 the form would span more
cells than **Most cells in one form** allows (32,000,000 to start), or
need more memory than the computer gives. The form is then fitted at the
finest of 2, 3, 4, 6 and 8 that is not refused (`finest_that_fits` in
`spec.rs`), and the editor says so in a note, `size_set_because`. The
sizes are tried from fine to coarse because the finest is nearly always
the one kept. A size refused as too large is refused by `check_size`
before its fitting begins, so each size passed over costs next to
nothing. The budget's search went the other way, from coarse to fine,
because a fit $`g`$ times coarser has about $`g^3`$ fewer cells to look
at; it fitted every size it tried and kept one.

A form steps up no further than its coarsest allowed size
(`Spec::coarsest_grain`). A wall or a band stays at least two bricks
thick: on a shell 2 thick, bricks 2 across left a third of its volume
wrong, because the wall then straddles the bricks and half fills each. A
solid sphere keeps four bricks to its radius, and so does a ring (a
circle built as a round tube) across its thickness (`RING_BRICKS_ACROSS`
in `spec.rs`). The ring was the torus, a form of its own held to four,
until it was found to be a circle built as a tube, which as a curve was
held to two. The torus's rule was kept: a ring of radius 120 and 16
thick is 929 bricks and 12.6% discrepancy at brick size 4, and 52 bricks
and 33.3% at size 8, where it no longer reads as round. A flat form's
depth stays a whole number of bricks, or coarser bricks would change how
deep it is. Past these sizes the form would no longer be the one asked
for, so a form too large even at its coarsest allowed size is refused.

Which rule a form takes is one of its facts (`Form::facts` and `Sizing`
in `spec/form.rs`). Furniture, placed bricks and a pillar are always built at
size 1, and so is glass, whose bars are one or two cells wide (7.14). A
maze and an arch of hedge are built at 1 unless refused as too much hedge
(7.11). A plant may step up as far as 8, with no coarsest size of its
own: its shoots and leaflets are a cell or two across at any size, and a
plant large enough to be refused at 1 has boughs thick enough to come
through in larger bricks (7.10). Every other form takes the finest size
that fits. The refusals are told apart by their variant of `BuildError`,
not by the words of their message.

### Where a form fits cleanly

A form fits well only where its surfaces land on the grid. A round arch
whose rise makes its radius 8.3 has a wall 2 cells thick running from 7.3 to
9.3 cells out. Bricks can only put it at 7 to 9, a third of a cell off all
the way round. At radius 8 the same wall sits on lattice lines and the
discrepancy halves. **Snap to best fit nearby** searches for such values
(`snap_best` in [editor/src/state.rs](../editor/src/state.rs)). It tries
each of the form's points a whole cell either way (and half a cell too when
the dots snap to half cells), and each size half a cell and a whole cell
either way. It keeps a change only if it improves the discrepancy by at
least 3%, so that it does not wander for the sake of noise. It repeats the
round up to three times, or once for a form that takes long to build, and
stops early when a round improves nothing.

## 10. Measuring the result

### Discrepancy

Every cell near the surface is sampled at 64 points, both for the form
(from its distance function) and for the bricks (from each brick's shape),
and the samples that disagree are counted
([core/src/report.rs](../core/src/report.rs), `measure`). This is
independent of whichever fitter made the bricks.

A regular grid of samples lines up with a 45° face, which would bias the
count. In a ramp's cell, a quarter of the samples lie exactly on its
sloped face. Counted all inside, the ramp would measure 62% of its box, and
counted all outside, 38%, where its true volume is 50%. So, for the bricks,
the middle half of those samples count as inside, which makes a ramp
measure exactly half (`inside_sampled` in `shapes.rs`). "Middle" is measured
from the ramp's own corners, so a ramp and its mirror image are counted as
mirror images. For the form, a sample exactly on its surface agrees with
whatever the bricks do there. Without that rule, a pyramid built exactly
from its own slopes measured 5% wrong.

### Surface survey

Volume cannot tell a slope from a staircase, as section 1 showed, so the
surface is measured separately ([core/src/surface.rs](../core/src/surface.rs)).
Every exposed face of every brick is sampled. At each sample, the direction
the face points is compared with the direction the form's surface points
there. The surface's direction is given by the **gradient** of the distance
function, written $`\nabla f`$: the direction in which $`f`$ grows fastest,
which on the contour-map picture is straight uphill, out of the form. The
angle between the two directions is

```math
\theta = \arccos\left(\hat{n}_{\text{face}} \cdot \frac{\nabla f}{\lvert\nabla f\rvert}\right)
```

Here $`\hat{n}_{\text{face}}`$ is an arrow of length one pointing straight
out of the brick's face, and dividing $`\nabla f`$ by its length makes it an
arrow of length one too. The dot product of two such arrows is the cosine of
the angle between them, and $`\arccos`$ turns it back into the angle. A
face that points exactly the way the surface does is 0° off.

The report gives the share of the outside within 10, 20, 30 and 45 degrees
of the surface, and the **stepped** share: level and upright faces that are
30° or more off the surface. Those are the treads and risers of a
staircase. Faces of a faceted curve are within about 20° of it, and a riser
on even a gentle slope is 60° or more off, so 30° separates the two
cleanly. The report also draws cuts through the bricks and the form
together.

## 11. Symmetry

A form that is its own mirror image should get bricks that are too. Two
things can break that symmetry: ties between candidate bricks, and the
direction in which a search runs.

Where two candidate bricks score exactly the same, they are almost always
mirror images on a plane of symmetry, such as the two ramps that could cap
a cell cut straight across. If the program took "whichever comes first", the two halves of a symmetric form would get
different bricks. So a tie goes to the best candidate that nothing ties
with (`least_unshared` in `shapes.rs`):

```rust
pub(crate) fn least_unshared(scores: &[(u32, u32)], plain: usize) -> usize {
    let shared = |s: &(u32, u32)| scores.iter().filter(|o| *o == s).count() > 1;
    let lowest = scores.iter().min().expect("no candidates");
    if !shared(lowest) {
        return scores.iter().position(|s| s == lowest).unwrap();
    }
    (0..scores.len())
        .filter(|&i| !shared(&scores[i]))
        .min_by_key(|&i| scores[i])
        .unwrap_or_else(|| {
            (0..plain.clamp(1, scores.len()))
                .min_by_key(|&i| scores[i])
                .unwrap()
        })
}
```

If the lowest score is unique it wins. Otherwise the lowest score that no
other candidate shares wins. If every score is shared, the choice falls back
to the first `plain` candidates, which are nothing and the full cube, since
those look the same from every side.

The outline search of 7.2 runs along the outline in one direction, so any
rule that does not read the same backwards would favour one side. Its costs are therefore written to be the same in both
directions. Each stretch is also solved from both ends, and if the two
answers differ, it is cut at its middle and each half is solved again.
Midpoints are rounded to the nearer lattice point on either side.

As a last guarantee, a mirrored form is checked, along each axis, for
whether it is its own mirror image about the middle of its bricks. Where it is, the bricks on the low side are
kept and the high side is replaced with their mirror images (`symmetrise`
in `spec.rs`). Tests build rings, arches and spheres and check that the
bricks are mirror images.

## 12. Limits

Curves tilted off the grid are fitted cell by cell, so their surfaces can
show stray pieces and steps. The outline methods need a curve lying flat
across the grid. For an arch standing at an angle to its grid, the editor
offers to turn the arch's grid instead (`State::line_up` in
[editor/src/state.rs](../editor/src/state.rs)). Bricks on a grid at an
angle are fitted as if the grid were level, so the arch is then an ordinary
flat outline.

A thin pipe's outline has few directions. No sloped side of a pipe's
outline may be deeper than its chamfer, so a tube under 6 cells across,
whose chamfer is one cell, can only use slopes of 1 in $`n`$.

A pipe has one chamfer, so its section is eight-sided whatever its size.
Building thick tori as spun profiles was tried and measured rougher.

A sphere's radius should end on the lattice. With the centre in the middle
of a cell, a radius of 12.5 or 13.5 ends on a lattice plane, and 13 does
not.

A hollow sphere needs a wall of about 2.5 cells or more to be laid out. A
wall of 2 above about radius 40 is fitted cell by cell and needs many
bricks. Laid-out shells with thin walls come out slightly thicker or
thinner than asked.

Where the two faces of a spun profile end on one circle, at the crest of a
lip or the bottom of a groove, the two rings share one outline, fitted for
the shallower of them. The deeper ring stands up to a cell proud just
inside the crease. Two faces that reach one circle going the same way, a
cusp, share nothing, and there the bricks that will not fit are still built
as whole cells. So are the bricks of a rim one cell wide. A wall of a spun
profile so thin that the boxes of its two faces cross is a staircase along
one face.

Thin forms read as a high discrepancy percentage. A band a few cells thick
is nearly all surface, and the disagreement is all at the surface.

Tilted flat curves cannot be filled. Only a curve lying flat across the
grid has an outline the two-dimensional fitter can fill.

A tree, bush or flower is fitted cell by cell, the roughest method, so
its trunk and limbs are stepped where a sphere's surface would be smooth,
and its discrepancy is high (7.10). A sunflower's seeds are too few for
its spirals to be counted. A hydrangea's head has a few dozen florets
where the plant's has hundreds. A bare tree's twigs are as thick as its
branch ends. Its smallest parts are two cells thick, so a
tree under about 40 cells tall has room for an outline and little more.
The leaves of an oak are balls of clusters and not leaves, and a pine's
needles are the shoots that carry them. A tree is not its own mirror
image.

Stepping stones need a flat band, a filled outline or a cube. Laid with
the gap at 0 they share their edges, but slivers remain at the rim of the
region and along some nearly level edges (7.8). A tile pattern is laid only
where a form is flat: it is not wrapped onto a curved surface, and the
curved part of a patterned form stays plain (7.9). Depth is one cell and
one kind to a style: bricks are bevelled, planks three tiles broad or more
are grooved, and cobblestone's mortar is sunk. A rug shows its full detail
only on a large floor (7.9).

### Why no machine learning

The quantity being minimised, the discrepancy, is exact and cheap to
compute. The one-cell case has a provable best answer found by trying every
option. The results are repeatable and symmetric. A trained model could at
best imitate that, and could not guarantee either property.
