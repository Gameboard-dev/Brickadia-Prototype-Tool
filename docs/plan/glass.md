# Glass: panes held in a frame

The user asked for a texture that glazes a form: "Could we add a 'glass'
texture ... This should work with spheres (where it creates a geodesic
dome with glass hexagons), archways (where it creates like a
greenhouse), and square stretched out." Panes are to be the game's Glass
material with a transparency slider, their size is to be configurable,
and domes may use hexagonal or octagonal panes. This page records what
the user's examples show, the settings and their limits, how each form
is glazed, how the glazing changes with size, how it is tested, and what
is still open. The code is [core/src/glass.rs](../../core/src/glass.rs),
and [algorithm.md](../algorithm.md#714-glass) explains the method in
full.

Patterns on curved surfaces were tried once and taken out at the user's
request, because flat tiles wrapped round a curve looked wrong. Glass is
different in kind: it is a structure, a frame of bars with panes between
them, and the user asked for it on curves. So each form is glazed the way
its own kind of building is, and the tiles of `pattern` are not used.

## What the examples show

The user's greenhouse, `Windowed.brz`, is 2,120 microbricks and wedges
laid by hand. It is a gable greenhouse 122 microbricks wide, 297 long and
about 110 tall: upright side walls 38 high, and above them a roof pitched
at 45 degrees on both sides. It is open at both ends.

| Part | Bricks | Size in microbricks |
|---|---|---|
| Panes of the side walls | plain microbricks, Glass material at intensity 2, warm white (234, 224, 214) | 1 thick, 18 tall, 30 long, in two rows |
| Rails between and under the side panes | plain microbricks, Plastic, dark grey (61, 61, 64) | 2 deep, 1 tall |
| Posts of the side walls | plain microbricks, Plastic, dark grey | 3 by 3, 38 tall |
| Roof panes | wedges 2 by 2 by 30 in pairs, Glass at intensity 2 | a sheet about 2 thick at 45 degrees, 30 long |
| Roof ribs | wedges 4 by 4 by 3, Plastic, dark grey | 3 wide along the length, about 4 deep |
| Purlins on the roof | small wedges 1 by 1 by 30, Plastic, dark grey | 1 to 2 across, about every 20 along the slope |
| Handles | a few wedges, Metallic, gold | 1 |

The length is nine bays of 30 microbricks of glass, each followed by a
rib 3 wide: 9 times 33 is 297. The pane is a microbrick thick and sits at
the middle of a frame two to four deep, so the frame stands proud of the
glass on both faces. This is the proportion the design keeps: the frame
is the wall, and the pane a thin sheet at its middle. The panes are 30
wide and 18 tall, and the posts 3 wide and the rails 1, which is why
glass has a pane width and height and a post and rail width of their own.

The user's second example, `Circular Window.brz`, is a round window 38
microbricks by 36 in a wall 10 deep: a ring of single-microbrick wedges in
dark grey, roughly 20 across, a cross of bars through the middle, a round
boss at the centre, and brown and tan bricks filling the corners outside
the ring. The boss is a pole brick, which Brickloft does not lay yet
(phase 8), so the glazed circle's boss is microbricks. The window has no
glass bricks; its openings are empty. It is the pattern for glass on a
circle: a rim, a boss, rings and spokes.

The file first named as the example, `Examples/Clipboard_2026-11-18_07-36-35.brz`,
holds green flowers, ferns and branches and no window. It is the same
size as `New Examples/Creeping Vine.brz` and is a plant.

## The settings and their limits

A glazed form carries seven settings for its frame and panes, saved as
one line, `glass = width,height,post,rail,corners,frame,floor`, followed
by the seven of stained glass (see Stained glass below), written only for
a form that has glass, so that the save of any other form is the text it
was before. Posts are the upright bars, so a pane's width is the space
between two posts; rails are the bars across, so its height is the space
between two rails.

| Setting | Range | Starts at | Why these limits |
|---|---|---|---|
| Pane width and height | 6 to 64 microbricks each | 16 and 16 | Below 6 a hexagon's corners are a microbrick apart and a cell cannot show them. Above 64 a pane is a wall of glass with a frame at its edge. 16 gives a dome of radius 30 about forty panes. A dome takes the width alone. |
| Post and rail width | 1 to 4 microbricks each, at least 2 at an angle to the grid | 2 and 2 | One microbrick reads on a flat face, as the user's rails do. At an angle a band of cells one wide breaks into cells touching only at their corners. Past 4 the frame is more than the glass. |
| Corners per window, on a dome | 3, 5, 6 or 8, a most | 6 | Each number its own tiling: triangles, pentagons, hexagons with twelve pentagons, octagons with squares. The user chose these four; a save asking for 4 or 7 is refused. A smaller dome steps down to fewer. |
| Frame | `blocks` or `poles` | `blocks` | Blocks are the form's own microbricks. Poles are Mode 2, designed below and not built: until they are, a frame asked for as poles is built as blocks. |
| Solid floor | 1 or 0 | 0 | A glass box's bottom face solid frame, or glass like the other five. The user asked for six panes, so it starts off (see A box below). |

The panes along a face, a band or a dome are made alike, to a microbrick,
and as near the asked size as a whole number of them allows; the count is
then held so that no pane is narrower than 6 or wider than 64, except on
a dome too small for even its fewest panes to be 6.

The game writes a material's intensity from 0 to 10. The user, who has
looked in the game, says 0 is fully opaque and 10 fully transparent. A
Transparency setting of 0 to 100%, written as a tenth of it, was the
sixth value until the user asked for colours with an alpha and for the
slider to go (2026-11-18). The panes' transparency is now the alpha of
the pane colour, which starts at 51 of 255, intensity 8, the 80% the
slider started at; every brick of a colour under 255 is written as glass
the same way (`glass::intensity`, and features.md, Transparency). One
constant, `glass::CLEARER_AT_HIGHER`, turns the scale round if that is
ever found to be otherwise.

## How each form is glazed

Every form is laid by one method. Three distance functions describe it:
the wall, which is the frame's; a thin sheet at the middle of the wall,
which is the glass's; and the bars. Each cell of the form's box is told
frame or glass by where its middle lies, and is then laid against the
wall (frame) or the sheet (glass). On a sphere or a dome a cell is kept
as a whole cube where its middle is inside, and left empty where it is
not. On an arch or a circle it is fitted with the 30 unit shapes and the
scoring of `fit_volume`, so its own curved faces slope. The frame's cells
are then joined into bricks among themselves, and the glass's among
themselves, so that no brick is half glass. The side of a bar is a step
of whole cells on every form.

Sloped bar sides were tried and taken out. After the first pictures the
user asked "whether the framing could use ramps and corner wedges to make
it smoother and less stepped". Cells at a bar's side were then fitted
against frame and glass together. Measured on the same domes against
frame and glass as they would be built exactly:

| Dome | Bricks, blocks / sloped | Samples wrong near a bar's side | Elsewhere | Frame volume, blocks / sloped / exact |
|---|---|---|---|---|
| hexagons, radius 30 | 7,167 / 7,876 | 933 / 734 | 527 / 530 | 5,626 / 5,697 / 5,676 |
| hexagons, radius 60 | 29,703 / 32,485 | 3,677 / 2,897 | 2,298 / 2,319 | 20,605 / 20,788 / 20,828 |
| octagons, radius 30 | 7,258 / 8,474 | 1,152 / 930 | 426 / 424 | 7,102 / 7,299 / 7,132 |

The sloped sides were a fifth closer where a bar meets its pane for a
tenth more bricks, and the user found them worse to look at: "The ramps
and corner wedges complicate it. Revert to the design before that". So
no bar, rib, purlin, rim, ring, spoke or boss has a sloped side. This
is Mode 1, the frame called Blocks.

Until the third pictures, the form's own curved faces were still sloped:
each cell was fitted against the wall or the sheet with the 30 unit
shapes and the scoring of `fit_volume`, and ramps were stretched over
the gentle slope at the top of a dome. The user asked for cubes alone
(2026-11-18): "The domes I am seeing in the pictures still use ramps. I
meant only cubes to be used in the domes ... using ramps/wedges this way
for the dome is not justified, results in an uglier outline, and makes it
more asymmetrical ... the sphere/dome WITHOUT the glass texture remains
unchanged. The geodesic texture applied limits it to only placing cubes."
Each cell of a glazed sphere is now decided by its middle alone. The
plain sphere does not reach this code, and a test pins its bricks at
five radii, whole, cut to a dome and filled, to those it had before the
change. The greenhouse and the round window were made cubes alone in the
same change; shown them so, the user asked for their sloped faces back:
"Yes. Definitely." They are fitted as before, and like the roof of
`Windowed.brz` and the ring of `Circular Window.brz` their curved faces
have ramps and wedges, while their bars' sides stay steps. The test
`an_arch_and_a_circle_slope_only_on_their_own_faces` checks that every
sloped cell of a greenhouse 9 thick lies within a cell of the frame's
faces or the pane's, where a sloped bar side would lie between them, and
that a round window's lie on its outline. It failed, as it should, with
the bars' sides sloped again.

Measured cell by cell, the sloped dome was already the mirror image of
itself across x, its stretched ramps included, at radii 30 and 60. So
the asymmetry the user saw was in how the dome looked, and not in which
cells it filled. A likely cause is that ramps lie along the grid's axes
and corner wedges across them at 45 degrees, so a curve facing along an
axis was smooth and one facing between two axes was stepped, and the
dome looked different from each side. Cubes step alike in every
direction. The symmetries the glazed dome keeps are those
its tiling shares with the grid, listed under the sphere below.

The frame is the form's wall at its Thickness (a circle's at its Depth),
and the pane is 2 microbricks thick on a curve and 1 or 2 on a box or a
circle (whichever puts it at the middle). A frame therefore stands proud
of the glass only where the wall is thicker than the pane, so choosing
Glass in the panel raises the Thickness to 4 on a sphere or an arch and 3
on a box, and a circle's Depth to 3.

A round window is also built at least 3 deep whatever its Depth says
(`glass::LEAST_WINDOW`). After the third pictures the user wrote:
"For the round window, the pane is the same thickness as the glass, which
doesn't look right. The pane needs to be centred, thinner than its frame
and set into it on both sides." The window was right at a Depth of 3 or
more, with the pane one cell thick at the middle. A circle's Depth starts
at 1, though, and only choosing Glass in the panel raised it: a circle
glazed over MCP, given glass in a save, or turned down to 1 or 2
afterwards had its pane fill the whole depth, as thick as its frame. Now
the build takes the depth up to 3, the panel's Depth slider starts at 3
for a round window, and a line under it says "A round window is at least
3 deep." when a saved window asks for less. A box glazed as one window
through a length of 1 or 2 had the same flaw, and the user asked for it
to be held to 3 as well: it grows a cell on each face, 1 through to 3 and
2 to 4, so that its middle stays where it was, and the panel says "A
window is at least 3 thick." The test `a_thin_window_is_held_to_three_through`
checks both. Each wall of a glass box is held to 3 the same way, and the
panel then says "A glazed wall is at least 3 thick."

### A sphere or a dome: windows of 3, 5, 6 or 8 corners

The user asked for "a slider for 'corners per window' which moves from 3
upward to maximum 8", and that "decreasing the dome size beyond a certain
extent switches the number of corners for each 'window' of the dome
down". After the third pictures they chose the values themselves: the
slider offers 3, 5, 6 and 8 and skips 4 and 7 (2026-11-18). Each number
of corners is its own tiling of the sphere
([core/src/glass/tiling.rs](../../core/src/glass/tiling.rs)), kept as the
edges of its windows:

| Corners | The tiling | Its fewest windows |
|---|---|---|
| 3 | triangles: a tetrahedron, an octahedron, or an icosahedron whose faces are cut into smaller triangles, whichever has its windows nearest the asked width | 4 |
| 5 | pentagons: the dodecahedron | 12 |
| 6 | hexagons with the twelve pentagons a sphere tiled so must have, the geodesic dome's own layout | 12 pentagons and 30 hexagons |
| 8 | octagons with a small square where four meet and a triangle at each of the cube's eight corners | 6 octagons and 8 triangles |

The slider runs over the four places in `glass::CORNERS` and shows the
number at each, so it moves as any slider does and cannot stop on 4 or 7.
The squares, once 4, were a cube's faces cut into a grid of equal angles;
their code is gone, and the octagons still lie over the same grid. A save
or an MCP call asking for 4 or 7 is refused with "glass, its corners is
`7`, and it is one of `3`, `5`, `6` or `8`"; any other number out of range
is held to it, as every setting's is.

Hexagons are the usual choice. Their windows are one shape, spaced
evenly to within 8% at frequency 2 and 22% at frequency 4, the
frequencies of domes of radius 30 and 60 with the usual settings. The
octagon dome's squares are small: at radius 30 a square is about 6.5
microbricks across, about 4 of glass inside a bar of 2.

The corners asked for are a most. A dome takes the most corners, of 8,
6, 5 and 3 and no more than asked, whose smallest window at the fewest
windows its tiling can have is still 6 across between its bars: a tiling
whose fewest windows are an angle θ apart fits a dome of radius R with
posts w when R θ - w is at least 6. With posts of 2:

| Radius | Corners, asked for 8 | Asked for 6, the usual | Asked for 5 |
|---|---|---|---|
| 21.3 and over | 8 | 6 | 5 |
| 14.5 to 21.3 | 6 | 6 | 5 |
| 7.2 to 14.5 | 5 | 5 | 5 |
| under 7.2 | 3 | 3 | 3 |

Without squares, a dome under 7.2 goes from pentagons straight to
triangles; squares had filled 5.1 to 7.2. Triangles need 4.2 to keep
their windows 6 across, and below that the tetrahedron's four are kept
however small, so every dome has a frame. The panel shows the number
used under the slider when it is fewer than asked, and MCP tells it as
`glass_corners_used`.

A glazed dome is decided cell by cell at the cells' middles, so it keeps
every symmetry its tiling shares with the grid, to the last cell. The
triangles, pentagons and hexagons are laid on a solid with a corner
straight up and one in the plane x = 0, and are their own mirror image
across x. Their other upright mirror planes are at 36 degrees to that one
(the icosahedron's) or at 60 (the tetrahedron's), and the grid has no
such planes, so across them the dome is a mirror image only roughly. The
octagons are laid on a cube, and are their own mirror image across x,
across y and across the diagonal x = y. A whole sphere of pentagons,
hexagons or octagons is also its own image through its middle. The test
`a_symmetric_form_is_glazed_symmetrically` checks each of these at radii
10, 30 and 60. A window crowns every dome but a triangle dome, whose top
is a corner where bars meet.

A dome or a segment has a rail round its flat rim, as a greenhouse dome
stands on a ring. The flat cut is put on a lattice plane, as the plain
dome's is, so the bottom row of cells is whole. A filled sphere is glazed
as a shell too, its wall the Thickness through, because a solid ball with
glass on its skin would read as a ball.

### An arch

An arch becomes a greenhouse. The arch is its flat band pushed through
its depth. The ribs are posts: slices of the whole band across the depth,
one at each end and others evenly between, the pane's width apart. The
purlins are rails: bars across the band at even steps of length along its
middle, one at each foot and others between, the pane's height apart.
Between them the glass is a sheet 2 thick at the middle of the band. An
arch too shallow for a pane between its end ribs has no ribs and is
glazed along its curve alone; a band too short for a pane between its
feet is all frame. A filled arch, an arch built as a round tube and an
arch of hedge are built plain, because none of them has a band to glaze.
The band's curved faces, inside and out, and the pane's are fitted with
ramps and wedges, as the roof of the user's greenhouse is laid.

**Built in phase 8** (`spec::legs`; algorithm.md §7.14, Glass on an
arch's legs): the plain pier is the band run on down, glazed as the
plan below asks, with the purlins as the walls' rails and a sill on the
ground; on columns the columns and plinths are frame and only the roof is
glazed, and a plinth is always frame. A filled, glazed arch is the arched
window (algorithm.md §7.14, The arched window).

A greenhouse with upright walls under its roof, like the user's
`Windowed.brz`, will come from the arch's pillars, the piers to the
ground planned in [architecture.md](architecture.md) Part 2, and not from
a form of its own (the user, 2026-11-18). A glazed arch with pillars then
has glazed walls. The pillars are not built yet. For glass, that work
must do the following.

- Lay the pier as part of the band. `glass::arch` glazes only a
  `Region::Stroke`, and the plan's union of the band and two rectangles
  (`Region::With`) would be built plain. A plain pier is the band run on
  straight down from each foot to the ground, `thick` wide, so it can be
  the same stroke with one more piece at each end. The glazing then needs
  no change: the purlins, counted along the band's middle, run on down the
  piers as the walls' rails, with one at each foot on the ground as a
  sill, and the ribs, slices across the depth, become the walls' posts in
  line with the roof's.
- Keep the joint whole. Where the curve leaves its foot at a slant, the
  plan cuts the band square and runs the rectangle up to the outer edge;
  as one stroke the joint is a corner of its middle line, and the length
  along it, from which the purlins are placed, must not jump there.
- Decide the plinth and the column. A plinth is a box under the pier, and
  a column is round; neither is a band. With glass, a plain pier is what
  is glazed; a plinth can stay plain frame under the wall, and whether a
  column is offered with glass at all is a question for the user then.
- Extend the tests. The symmetry test's greenhouse from foot to foot, and
  `an_arch_and_a_circle_slope_only_on_their_own_faces`, should take an
  arch with pillars, whose upright walls are flat and so have no slopes.

### A box

A box becomes a hollow glass box, whether it is filled or not. The user
wrote (2026-11-18): "There is an issue with Glass texture for cubes. It
only sets one glass pane for a cube, incorrectly, in the centre. It needs
one independent glass inset for each face of the cube. Six in total."
Until then a box was glazed on its walls and roof only when it was hollow
and long enough, and a filled box, the Cube's usual state, was one window
through its shortest length with a single pane in the middle.

Now each of the six faces is a wall of its own: a frame round its edge,
bars across it both ways, and panes at the middle of the wall's depth, so
the frame stands proud of the glass inside the box as well as out. The
inside is empty. A cell in two walls at once is on an edge or a corner of
the box and is frame. Along x and y the bars are posts, and along z
rails, so a side wall's panes are as wide and as tall as asked and the
roof's and the floor's are the width both ways. The wall is the box's
Thickness, held to at least 3 (`LEAST_WINDOW`), since a wall of 1 or 2
cannot hold a pane thinner than itself at its middle.

Each face counts its bars along its own opening, the part inside the
walls that cross it at its edges, with those walls standing for the two
end bars. Counted along the whole side, as a window is, every pane next
to an edge was a cell narrower than the rest with walls of 3 and posts of
2, because the wall covered part of it. Two faces that share an edge have
the same opening along it and so the same bars, which meet at the edge.

**Solid floor** makes the bottom face solid frame, as the glass room's
floor was before, for a greenhouse standing on solid ground. It starts
off, because the user asked for six panes. It is the eighth value of the
glass save line; the save format is unreleased, so the version stays 3.

A box too thin to hold two walls back to back with a gap between them is
one window through its shortest length, the axis the plain cube lays a
pattern through. The rule is that a box is a glass box when every side is
longer than twice its wall (the wall held to 3, as above), so with the
usual walls every side must be 7 or more. The gap keeps the two windows
apart: with none, the two walls of a box 6 through would be one slab with
two panes in it. A window less than 3 through is held to 3, as before,
so a pane-like box 20 by 1 by 16 is a window 3 thick with its pane at the
middle.

The panel greys the cube's **Solid** tick while the box has glass, and a
line under it says "Glazed, a box is hollow whatever Solid says." The
tick keeps its value for when the glass is taken off. The **Wall
thickness** slider, hidden on a solid cube, is shown on a glazed one, and
the **Solid floor** tick is greyed on a box glazed as one window, which
has no floor.

The user's greenhouse is rebuilt from three forms: two thin boxes for the
side walls, with panes 30 wide and 18 tall, posts of 3 and rails of 1,
and a triangular arch for the roof, with panes 30 along its depth and 20
up its slope. Its walls come out as the user's do: nine bays of two rows
of panes 18 tall, 3 thick. Until the arch's pillars are built (see An
arch above), this is how a greenhouse with upright walls is made.

### A circle

A circle becomes a round window, after the user's: a rim round its edge,
a boss at its middle, rings between, and spokes from the boss outwards.
The rings are rails, placed from the boss to the rim the pane's height
apart. The spokes are posts: a cross of four at the least, and between
each ring and the next as many as keep the panes about the pane's width
round their outer edge, doubled as often as that needs, so every spoke
runs on from the ring where it starts out to the rim. A circle built as a
ring and not filled is glazed as an annulus, with a rim at both edges. A
spoke along an axis is a whole number of cells wide: about a cell's
middle, where a circle's point usually is, that is an odd width, so a
spoke of 2 is built 3 there. The user's own spokes are 1 wide.

### A rotunda, a vault and a round greenhouse

**Built 2026-11-22** (`rotunda.rs`, `glass/rotunda.rs`). The user asked
(2026-11-21) for a dome "dragged up (taller than a hemisphere)" to gain
upright glass walls under its domed roof, a rotunda or conservatory, and
for elongating it to be a choice: **Stretch**, the dome scaled into an
ellipsoid as before, and **Vault**, "a straight section in the middle
with rounded ends: a long vault with domed ends"; both together a tall,
long greenhouse. And (amended 2026-11-22) for a filled circle with Glass
more than 1.5 times as deep as a circle starts to be a circular
greenhouse, upright glass walls round it under a roof of a dome, a cone
or flat, sharing the rotunda's code.

Raising is a stretch too, so one list, **Elongate**, decides both: Vault
straightens whichever axis is longer than the round part, upright walls
when it is z and a barrel when it is x or y, and Stretch scales every
axis. Stretch is the usual, because a raised dome made before is an
ellipsoid, and the user's rule is that forms already made keep their
bricks; with walls for a raised dome always, every tall dome saved would
have changed. A Vault sphere no longer than round is the Stretch one's
bricks.

The plain shape is the round part's middle section pushed straight along
whole cells (algorithm.md §7.3, A vault), so the walls are as smooth as
the dome. The glass's bars follow the part a cell is on: the dome's
tiling on the round part; on a wall, posts evenly round (a multiple of
four) and rails the panes' height apart, with a rail at the foot and one
where the dome begins; on a barrel, ribs across it the panes' width apart
and purlins along it evenly round its arch. The tiling is not run on down
the walls: on a straight part it is the same line all along, and an edge
of it near the join would make a whole wall frame; the rail at the join
takes up the difference between the dome's bars and the walls' posts, as
a ring beam does on a real conservatory.

A circle facing X or Y stands upright, a window in a wall, and a deep one
is a window in a thick wall; so only a circle lying flat, facing Z, is a
greenhouse, standing up from the ground. A round greenhouse is that solid
standing along the circle's axis: walls
the Depth tall, in the cells the plain circle's depth fills, its wall the
Thickness centred on the circle's line, under a **Roof**: Dome (the
rotunda's, as tall as the radius), Cone (as tall) or Flat (a lid within
the walls' height). A cone and a flat lid have the walls' posts carried on
up as rafters and rings round them along the roof. At or under the
threshold the circle is the round window, as before. Its wall is the
Thickness and not held to anything: 4 or more stands the frame proud of
the 2-thick panes, as on a dome.

## How detail scales with size

On a sphere of radius `R`, the middles of neighbouring panes are
`R * atan(2) / f` apart over the surface at frequency `f`, so the
frequency is the nearest whole number to `R * atan(2) / (width + post)`,
held to the pane limits and to between 1 and 63 (39,692 panes on a whole
sphere). At frequency 1 the dome is twelve pentagons, at any size.

The bricks grow with the area of the wall, not with the number of panes.
A hexagon dome of radius 30 is 2,573 bricks and one of radius 60 10,652,
against 2,248 for the plain dome of radius 60; the octagon dome of radius
30 is 2,838. Built with sloped faces they were about 7,200, 30,000 and
7,300, because a sloped cell joins with few others; cubes join into long
bricks along the grid. Cubes are further from the true dome: measured
against frame and glass built exactly, the hexagon dome of radius 30 gets
2,657 cells' worth of samples wrong, where the sloped one got 1,460, and
the frame's volume is 5,712 against the exact 5,676. Each builds in under
a tenth of a second. Glass is laid at single microbricks whatever Brick size and Brick
budget say, because a bar two microbricks wide has no coarser form.

On an arch the purlins follow the band's length and the ribs its depth,
each counted as a face's bars are. On a glass box each face is counted
along its own opening, and the bars of neighbouring faces meet at the
edge, since both are counted from the same opening. A round window of radius 10
with the usual settings is mostly frame: the boss, one ring, a cross of
spokes and the rim; at radius 20 it has eight spokes, and at 40 two rings
of panes.

## The tests

The tests are in [core/src/glass/tests.rs](../../core/src/glass/tests.rs),
with one each in `editor/src/brz.rs` and `editor/src/mcp.rs`.

| Test | What it would catch |
|---|---|
| `a_glazed_forms_panes_are_glass_and_its_frame_is_not` (brz) | A pane written as plastic, a bar written as glass, or the wrong intensity, on a dome, a dome turned on its side, a greenhouse and a glass box |
| `every_brick_is_frame_or_glass_and_both_are_there` | A brick with no part, a form all frame or all glass, two bricks in one cell, on every form |
| `a_window_has_its_pane_at_the_middle_of_a_frame_through_its_depth` | A pane off the middle of the wall, or a bar short of the wall's depth |
| `panes_are_within_the_limits` | A pane narrower than 6 or wider than 64 at any length from 3 to 400 with every bar width, panes of unequal width, bars that are not their own mirror image |
| `a_window_has_panes_and_bars_of_the_sizes_asked` | Pane width and height swapped or ignored |
| `a_glazed_sphere_is_cubes_alone` | A ramp, wedge or corner piece on a glazed sphere, or on domes of every number of corners at radii 5, 10 and 30 |
| `an_arch_and_a_circle_slope_only_on_their_own_faces` | A greenhouse or a round window with no sloped faces, or with a sloped piece off its own surface, such as on a bar's side |
| `a_thin_window_is_held_to_three_through` | A box glazed as one window 1 or 2 through built so, with its pane as thick as its frame, or off the middle; the panel not told; a box 5 or 6 through taken for a glass box, or one 7 through not; a glass box's walls of 1 or 2 built so, or the panel not told |
| `a_dome_is_closed_and_has_a_pane_at_the_top` | A hole in the dome in any of 400 directions, a frame in pieces, no window at the top, for 3, 5, 6 and 8 corners |
| `a_domes_bars_keep_their_width` | A frame more than a twentieth off its exact volume, for every number of corners |
| `each_number_of_corners_is_its_own_tiling` | A tiling with the wrong edges: the tetrahedron's 6, the dodecahedron's 30, the 120 of hexagons at frequency 2, the truncated cube's 36, and the octahedron's 12 |
| `a_smaller_dome_has_windows_of_fewer_corners` | The step-down at the wrong sizes or through 4 or 7, a number set in code not taken to the one offered below it, or the number used not told |
| `a_glazed_box_is_a_hollow_box_of_six_glazed_faces` | A filled cube 30 on a side, or a box 60 by 20 by 20, glazed with a face of no glass, glass in the floor with Solid floor on or none without it, anything inside, glass on an edge or on either surface of its wall, a pane with frame beside it along the wall's depth, a bar short of the wall's depth, or a filled box glazed otherwise than the same box hollow |
| `a_box_without_glass_is_unchanged` | A plain box, solid or hollow, about 30 on a side, 60 by 20 by 20 or 20 by 1 by 16, whose bricks differ from those of commit 88dadd9, before the glass box |
| `a_round_window_has_a_boss_and_spokes` | A round window without its boss or its cross of spokes, or without glass |
| `a_round_window_has_its_pane_set_into_its_frame` | A round window at a Depth of 1 to 6 whose pane fills its depth, is off its middle, or is not 1 thick (2 at an even depth); a window built less than 3 deep |
| `a_small_sphere_still_has_a_frame` | A small dome with no frame above its rim, at radius 4.5 to 10 |
| `a_symmetric_form_is_glazed_symmetrically` | A cell whose image is not the same part: domes of every number of corners at radii 10, 30 and 60 across x, octagon domes across y and x = y as well, spheres of 5, 6 and 8 corners through their middle, a glass box and a glass cube across x, y and z (with a solid floor, not across z), a window, a greenhouse and a round window across their mirror planes |
| `glazing_is_the_same_every_time_and_on_any_number_of_threads` | Bricks that depend on the run or the number of threads |
| `glass_on_another_form_changes_nothing` | A curve given glass built differently from one without |
| `glass_is_saved_and_read_back` | A setting lost or moved in a save, the solid floor among them, a value out of range kept, corners of 4 or 7 read without a message naming 3, 5, 6 and 8, a save of a form with no glass changed |
| `a_sphere_without_glass_is_unchanged` | A plain sphere, dome or filled ball of radius 5, 10, 20, 30 or 60 whose bricks differ from those of commit 9960617, before glazed domes were made of cubes |
| `alpha_maps_to_intensity` | An alpha mapped to another of the eleven steps than the nearest, in either direction of the constant, or 243 to 254 not glass at 0 |
| `a_dome_is_glazed_when_asked_and_its_glass_is_told_back` (mcp) | Glass not offered or not told back over MCP, the solid floor among it, the wrong colours, the glass not drawn seen through, glass not taken off by `none` |

Several of these failed on a first build and found real faults. The
symmetry test found that an even number of panes in an odd length put the
middle bar half a cell to one side; such a length now takes an odd number
of panes. It also found that a round window's spokes, measured by an
angle round the whole circle, were mirror images only to within rounding;
they are now measured in the quarter the place is in. The dome test found
four frame cells standing apart at the rim, where the cut through the
middle of a row of cells left half cells; the cut now goes to a lattice
plane as the plain dome's does. The pictures found two faults the tests
did not: seams down the sides of a round window's upright and level
spokes, whose edges were half way through cells, and a notch at each end
of its rim.

## The user's answers

The user answered the first round of questions on 2026-11-18. The game's
intensity runs from 0 opaque to 10 clear. Panes have a width and a height,
and posts and rails a width each. About 30,000 bricks for a large dome is
accepted for now. A glass room's floor is frame. A circle is glazed with
rings and spokes after the round window. The editor draws the glass seen
through. After the second pictures: the domes look good; the sloped bar
sides look worse than blocks; a small dome must have a frame; and a dome's
windows have from 3 to 8 corners, fewer on a smaller dome. After the third
pictures: a glazed sphere or dome is cubes alone, and the plain sphere is
unchanged; the slider offers 3, 5, 6 and 8 corners and skips 4 and 7,
which answers whether 7 should be 6; and a round window's pane is centred,
thinner than its frame and set into it on both faces. After the fourth
pictures the user accepted them, the round window at radius 40 in
particular, and answered the open questions: pentagons going straight to
triangles below a radius of 7.2 is acceptable; the greenhouse and the
round window keep the sloped faces of their curves, and domes and spheres
stay cubes alone; a box glazed as one window is held to 3 through as the
round window is; the round window's layout is right; and a greenhouse's
upright walls will come from the arch's pillars. On seeing a glazed cube
with one pane in its middle, the user decided that a glazed box, filled
or not, is a hollow glass box with each face glazed on its own and its
edges and corners frame; that a Solid floor tick makes the bottom face
frame; and that a box too thin for two faces back to back stays one
window.

## Stained glass

Built on the branch `stained` (2026-11-19). The code is
[core/src/glass/stained.rs](../../core/src/glass/stained.rs) and the
forms' parts of [core/src/glass.rs](../../core/src/glass.rs);
[algorithm.md](../algorithm.md#714-glass), Stained glass, explains the
method. The user's answers of 2026-11-19 replaced the plan written the
day before, whose decisions are noted below where they changed.

### A kind of glass on every glazed form

The user: "Set 'Stained Glass' as a 'Kind' under 'Glass' texture, rather
than having a separate texture." The Glass texture has a **Kind**
drop-down, **Plain** (glass as built before, still recoloured by its
colours) and **Stained Glass**. It is offered on every form plain glass
is: "Plain Glass applies to the same forms that Stained Glass applies
to." These are the circle, the arch (every arch type, the Conic among
them), the cube, the sphere and dome, and now the spline.

The sphere and the dome were first to be left out, having no flat face.
The user then asked for them in: "you could offer the stained glass kind
here, but it would just use the exact same algorithm as the glass but
would be coloured." A stained dome is the plain geodesic dome cell for
cell, each pane one colour from the seed, with no picture; the panel
shows the plain kind's pane and bar sliders and the corners there, and
the Colours slider, and hides the Subject, Piece size, Lead width and
Border.

The spline was the builder's call. It is in, plain and stained: a spline
whose points lie in one plane along the grid is the same flat band, or
filled outline, as an arch, and the arch's glazing takes any band at no
cost. Its band is a greenhouse along it (a curved glass wall where it
stands upright), and its filled outline a window of that outline (a rim
with posts and rails across, `glass::outline`). A spline out of its
plane, or a round tube, has nothing to glaze: its glass is taken off,
its Texture set to none, and the panel says why, under the fallback
rule below. The revolve, the pyramid and the rest have no glass.

### Lead round each piece

In stained glass the lead runs round each piece of glass, wherever two
pieces meet, and is not a grid laid over the colours; the user chose this
over a grid. A stained face is first a map of coloured pieces (a
`Picture`), and its lead is then drawn along every edge between two
pieces, a cell or more wide. The Mode 1 rule holds: each cell is lead or
glass by its middle. A lead cell is laid as the frame is, the form's
whole wall, and a glass cell as the pane is, the sheet at its middle, so
the pane is set into the lead as plain glass's is into its frame. The
face's own edge is the plain form's frame: a round window's rim, an
arched window's band and sill, a box's walls. A lead of 1 parts every two
pieces at any angle (algorithm.md explains why), where a plain bar at an
angle must be 2.

### The outline is the plain form's

"If a 'painting' would look poorly on a curved surface it minimizes
colour changes along that curve to maintain curvature which is
important - textures shouldn't significantly alter form topology or
shape." Every cell is fitted, frame or glass, by the plain form's own
code before any colour is chosen; a colour only chooses between the two
shapes a cell already has. So a stained form is the plain form except
where a cell is lead in one and glass in the other, and a window's
outline, its sloped cells, is the plain window's in every slice of its
depth. Ramps are stretched over gentle slopes exactly as plain glass
stretches them, shape first, and each stretched ramp is then one colour,
its middle cell's. They were first stretched only over cells of one
colour, which cut a long ramp into one-cell steps wherever a colour or a
lead line crossed its run, and the coordinator found that against the
user's rule. The price of shape first is that on a gentle slope a lead
line crossed by a ramp loses its cells there and two colours touch: on
the usual stained greenhouse (radius 20, 60 deep, pieces 8) 44 of some
20,400 faces between two cells of glass, a fifth of a percent, all at
the crown where the slope is gentlest. The lead is not thickened to hide
it. Where the glazed
surface itself curves, on a greenhouse's roof or a spline's band, pieces
are three times as long round the curve as along the depth, so colour
changes come mostly where the surface is straight, and the lead between
them follows the curve as a rib does.

### Multiple colours, or a picture where there is room

"Have it only appear for those forms where it is appropriate and can
demonstrate either multiple colours, or a more detailed either
Rose/floral or religious or landscape/fairytale picture on larger
canvases."

| The face | Stained glass |
|---|---|
| a flat face at least 24 microbricks across in its shorter direction: a round window, an arched window, a spline's filled outline, a box's face | a picture: Floral, the rose window |
| a smaller flat face | coloured pieces: a round window's rings and spokes, a box's square quarries, a grid of quarries in an arched window or an outline |
| a greenhouse, a spline's band | stripes along the curve to start, or across it, or random pieces along the curve |
| a ring | coloured pieces, random or striped |
| a sphere, a dome | the plain panes, each one colour: random to start, or in rings by height |

**The threshold, 24.** At 24 across a rose has four to six petals of 4
or 5 cells round a gold middle; at 12 a petal would be a cell or two. The old plan's tiers (one
colour a pane under about 12, a subject from about 24) are kept in
effect: under 24 is coloured pieces, which at 12 and under is a few
pieces each of one colour. A round window of radius 12 is just large
enough for a picture.

**The picture** is drawn by rule in Rust from the seed, each part in the
colour of what it is: **Floral**, a rose window (a gold middle, a ring
of petals and a second between them, a green wreath; in a tall window
the flower at the head over its stem and leaves). **Any**, the usual,
lets the seed choose between the rose and coloured pieces. Large parts
are cut into pieces of about the piece size: on a box's face on a square
grid, in a round window in rings cut round, elsewhere about scattered
points. No image model and no picture files yet: those come later
(pictures from files, then the prompt bar of phase 9), and come in
through the same `Picture`, their colours reduced to the stained set and
each patch of one colour a piece (`Picture::of`).

A Figure (a haloed figure under a canopy) and a Landscape (hills, sky, a
tree and a tower) were built first and taken out after the user saw
them (2026-11-19): the figure was "too simple and doesn't look right on
a round window", and the landscape "too simple, and inconsistent with
real life stained glass depictions in churches, cathedrals". The user
kept the rose and coloured pieces.

**Square forms get square windows.** A box's faces are glazed in square
quarries in a lead grid: plain glass's bars with panes the piece's size
both ways and bars the lead's width, each quarry one colour by its place,
the count kept nearest square pieces. A face large enough for a picture
has a square border, gold squares at its corners and straight bands of
pieces between, round a central panel holding the picture, whose large
parts are cut on a square grid as quarries are. Each face draws its own
picture from a seed of its own, so a box shows six; a face too small for
one keeps its quarries.

### What real windows measure, and the rose and pieces after them

Six photographed church windows (two rose windows, four lancets) were
measured by program for reference only, and nothing of them is kept here
(2026-11-19). Their glass is 37% clear or pale, 29% gold and amber, 19%
light blue, 5% red, 4% deep blue, 3% violet and under 2% green, five to
nine colour families each. Lead is 24% to 41% of a window, and a piece's
run of glass is 2.5 to 7 times a lead's (4.5 the middle). A rose window's
lead runs all the way round at about a quarter and a half of its radius,
and its pattern grows finer outward: 6, 8 and 24 round one, 4, 8 and 16
round the other. Random pieces now take the colours in those shares, and
the rose is laid out so: a blue boss in a gold middle, petals on clear
glass to a half of the radius, a second ring of petals on clear glass,
and an outer band of medallions three to a petal. A first pass, for the
user to judge; real lead is heavier than the usual lead of 1 against
pieces of 8, which was kept.

### Stripes

The user asked for stripes on seeing the stained greenhouse ("the
'greenhouse-stained' would look better striped (in either of two
directions) than random"), then for diagonal stripes and for the colours
to come "in a non-repeating sequence", and last for stripes to be a
choice under Geometric beside the random pieces, which "look good for
spheres, particularly". So Geometric has a Pattern, Random or Striped,
and stripes a Direction: along or across a band's curve; upright, level
or diagonal on a flat window, upright and level being the two ways a
window's own frame runs, so that a stripe never meets the jambs or the
sill at a slant. Diagonal stripes on a curve were tried in the plan and
not built: the user decided against them (2026-11-19), and a band asked
for them is striped Along, with a note under the fallback rule. A dome's
stripes are rings of whole panes by height, which changes nothing of its
frame or panes. Each stripe is a piece wide, the lead runs between
stripes, and their colours run through the whole set in an order drawn
from the seed with no two neighbours alike and no period (with three
colours or more). A greenhouse or a spline's band starts Geometric,
Striped, Along when Stained Glass is chosen in the panel; MCP and a save
take the values given, Random where the pattern is left out.

### The settings

Chosen to be few, each with a reason in the code (`glass::Glass`):

| Setting | Range, start | Why |
|---|---|---|
| Subject | Abstract: Any, Cathedral, Geometric, Grisaille, Rose; Pictorial: Floral; Any | two families, clearly apart (the user, 2026-11-23): abstract subjects drawn by rule, pictorial ones pictures of things. The family is read from the subject, not saved. Any is the seed's choice between Cathedral and coloured pieces |
| Piece size | 4 to 32, 8 | one size for what the eye sees as one thing, a piece of glass: quarries, a round window's rings and spokes, a picture's cut sky. 8 gives a round window of radius 12 three rings of pieces |
| Lead width | 1 to 3, 1 | lead runs every way round a piece, so it is one width and not posts and rails; thin beside its glass, as real lead is |
| Colours | 2 to 8, 6 | how many of the set coloured pieces are drawn from; 4 is the jewel set (blue, red, green, gold). A picture colours its parts by what they are |
| Border | 0 to 8, 2 | a band of pieces round a picture, as a medieval window has; narrow by default to leave a small face to its picture |
| Seed, Another | | another pattern or picture, and the next set of colours |
| Pattern | Random, Striped; Striped on a band, Random elsewhere | under Geometric: the user asked for stripes (2026-11-19: "the 'greenhouse-stained' would look better striped") and to keep random pieces beside them ("It looks good for spheres, particularly") |
| Direction | Along, Across, Diagonal; Along | which way stripes run: along or across a band's curve, upright, level or diagonal on a flat window. Diagonal is for flat windows alone (the user, 2026-11-19) |
| Period | Mixed, 13th, 14th, 15th century, Grisaille; Mixed | the measured colour shares of each period (2026-11-20); Mixed is the colouring of before, so saved glass is built as it was |

The panel shows each only where it changes something: no Subject on a
form with no flat face, Colours for coloured pieces and Border for a
picture. Stained glass hides the plain kind's pane and bar sliders but on
a dome. The settings are saved after the floor on the glass line (`glass
= width,height,post,rail,corners,frame,floor,kind,subject,piece,lead,colours,border,seed`),
so a save made before them opens as plain glass; save version 3 is
unreleased, so the version stays 3. Period follows the Direction at the
end of the line; the Rose and Tracery that followed it went with the
measured presets (2026-11-23).

### Colours

Stained glass has sets of its own: the lead, then eight glasses in a
fixed order of what they are for (a blue, a red, a green, a gold, a pale
glass, a violet, a deep blue and a leaf green), each at an alpha of 102,
the game's intensity 6, the Tiffany lamp's: at a plain pane's 51 the
colours wash out to tints. The first set is the plan's jewel set, ruby,
cobalt, emerald and amber in a dark grey lead; then a deeper medieval set
in black lead, a paler Art Nouveau set, and a warm set in a bronze lead.
Changing the Kind brings the kind's colours unless the colours are the
player's own.

### Fallbacks

"If it falls back, a clear fallback message must be shown and why, and
it must actually set the correct [setting] it is on to avoid user
confusion." `glass::settle` runs before each build, as the orders of a
pillar and an arch's column are settled. A picture asked for where none
can be drawn (a face under 24, a dome, a band, a ring) sets the Subject
to Geometric, and the panel says what was built and why, under the
Texture list, until the form's size or the Subject changes; MCP says it
as `glass_set_because`. A spline that cannot be glazed has its glass
taken off in the same way. Any never falls back, since it asks for
nothing in particular; the panel names the subject the seed chose, and
MCP tells it as `glass_subject_used`.

### Glass on top of an arched window, fixed

The user saw "thin glass pieces ... placed outside the arch, on top" on
the Glass texture for arches (2026-11-19). It was a fault of plain glass
as well, from before stained glass, and it was only on filled arches,
the arched windows: a cell whose middle lay just past the band's outer
face was outside every bar, since the band was measured by its distance
from the curve, which is positive on both sides of it, and so the cell
was glass, fitted as a thin sloped piece over the frame. Greenhouses were
not touched. Now everything outside the opening is frame. The plain
arched window's pinned bricks changed on purpose (102 to 76 at the
pinned size); nothing else of plain glass changed.

### An arched window cut flat at the top, fixed

The user saw a pointed arch lose its point under any glass (2026-11-23:
"The arch loses its shapes and becomes flat at the top when any glass
texture is used"): its top a level row of cubes and its sides squared
where the curve leaves the piers. An arched window is its band and all
the band encloses, but the box `spec::planar` lays it in was padded as a
fill's, a cell past the band's middle line, and a band more than 2 thick
reaches half its thickness past that line, so the box cut it. It was so
from the first arched window on legs (1e61339, 2026-11-18), and not from
the Cathedral's later work. The box now reaches past the band on each
side and above (`spec::band_room`); not below, where the band ends at its
feet or on the ground, so a stripe counted from the box's bottom stays
where it was; the face's size, which a picture is planned at, is measured
as before, and the picture is drawn on the box it had, so every picture
is cell for cell what it was. Under every glass the window is the same
outline, its point and its ramps whole. The arched windows' pinned bricks
changed on purpose (plain glass 62 to 71 at the pinned size, by the cells
the box had cut); nothing else changed.

### The tests

| Test | What it would catch |
|---|---|
| `plain_glass_is_unchanged` | plain glass's bricks changed on any glazed form, against the build of commit 3e7042d; the arched window pinned again on purpose with the fix below |
| `an_arched_window_is_its_arch_at_any_thickness_and_glass` | a cell of an arched window's outline (the band and all it encloses, by cells' middles) not built, or an outline that differs between kinds of glass, on six arch types 2, 4 and 8 thick, under plain glass and five stained subjects (seen to fail before the fix above) |
| `no_glass_lies_outside_a_glazed_arch` | glass outside a window's opening or a greenhouse's band, or any cell more than a cell past the plain arch's own cells, on every arch type at three sizes and three thicknesses, with and without legs and fill, plain and stained (seen to fail before the fix below) |
| `stained_glass_keeps_the_plain_forms_outline_and_shapes` | a stained cell shaped otherwise than the plain one of the same part, a cell built in one kind alone that is not frame there, a window's outline changed in any slice, a stained dome not the plain dome cell for cell; on every offered form and subject (seen to fail with a round window's rim taken off) |
| `lead_runs_round_every_colour` | two colours of glass side by side with no lead between, but at a ramp stretched over a gentle slope (shape first), on every offered form and subject, or a form of one colour |
| `a_stained_forms_ramps_are_the_plain_forms` | a cell whose brick, across its slope, is shaped otherwise in stained glass than in plain where both kinds give its brick's cells the same parts, on every offered form and subject |
| `a_stained_greenhouse_is_the_plain_ones_frame_on_any_band_and_on_columns` | a stained greenhouse (random, striped along or across) whose frame is not the plain greenhouse's cell for cell, on bands 4, 6 and 12 thick and on piers and every order of column; replaced the brick-for-brick test of 2026-11-19 when the lead left the wall (2026-11-20; seen to fail on the old lead) |
| `a_stained_box_is_glazed_in_square_quarries` | a patch of glass on a box's face that is not a rectangle, or one more than 2 longer one way than the other |
| `a_greenhouse_changes_colour_less_round_its_curve_than_along_its_depth` | colour changes round a greenhouse's curve as often as along its depth (seen to fail with pieces as long as they are wide) |
| `a_picture_where_none_can_be_drawn_falls_back_and_says_why` | a picture asked for on a small window, a dome, a greenhouse or a ring not set to Geometric, or not said; a note where nothing fell back; a spline out of its plane or a tube glazed |
| `an_older_save_opens_as_plain_glass` | a save made before stained glass read as anything but plain glass; a stained setting read from the wrong place |
| `a_flat_spline_is_glazed` | a spline's band or outline not glazed, or the outline's pane off the middle |
| `stripes_use_every_colour_in_no_fixed_order` (stained) | two neighbouring stripes of one colour, a colour of the set unused in twice its count of stripes, an order with a period up to three times the set (with three colours or more), or one order for every seed |
| `diagonal_stripes_on_a_curve_fall_back_to_along` | diagonal stripes kept on a greenhouse or a band, or no note; a flat window's diagonal stripes changed; Any not striped on a band or not random on a dome |
| `neighbouring_stripes_are_never_one_colour` | a striped round window, upright, level or diagonal, that does not use every colour of the set |
| `a_stained_domes_panes_are_each_one_colour` | a stained dome in fewer than four colours, or given a picture |
| `no_two_pieces_meet_without_lead` (stained) | two pieces side by side without lead at any lead width, for every subject; more lead at a width of 1 than the heaviest church window measured, 41% |

### The redesign from the research (2026-11-20, step 1)

The user approved a redesign after the written research
(brickloft-notes/windows-research/report.md), in four steps; this is the
first. Its code is `core/src/glass/{cut,palette,rose,grisaille}.rs`, and
algorithm.md 7.14, The pictures, explains the method.

- **The real-glass cut.** A picture's parts are cut into pieces as a
  glazier cuts them (report 5.1): points about 6 apart across the drawing
  and 12 along it at a Piece size of 8, each cell to its part's nearest
  point by that stretched distance, slivers joined to the piece beside
  them, lead of 1 between every two pieces, and so every change of colour
  on a lead line. Coloured pieces (Geometric) keep their quarries,
  rings and stripes.
- **Period palettes.** Each colour family's share of the glass, averaged
  over the report's measured windows of each period: 13th century (four
  windows), 14th (two, the nearest the report has: a gap of its, no
  window of 14th-century glass alone), 15th (York's two; Sainte-Chapelle
  left out as the report's outlier), grisaille (0.92 white and yellow, the
  report's "yellow" being aged white, split 0.80 to 0.12). Mixed, the
  start, is the colouring of before.
- **The rose rebuilt** from the measured presets, at most 2 pi r / 6
  spokes a ring, halving or joining rings below that, Petal or Wheel; more
  detail as the window grows, and a note (`detail_held_because`) below a
  preset's full size: Paris from radius 64, Chartres 60, York 88.
- **Grisaille**: white lozenge quarries, a mirrored pair of stems with
  leaves and bosses, a coloured fillet. Its quarries are 1.5 times the
  Piece size, not the report's 6 to 8 cells: at a lead of 1 cell those
  are a quarter to a third lead, against the report's own dark share of
  0.15, and the dark share was kept.

Tests: `glass::tests_stained` (lead at every change of colour, pieces'
sizes and length, the periods' shares on a rose and on grisaille, each
preset's spokes and the cap, detail rising with size, no two bricks in a
cell, mirror and turn symmetry, and the stained glass of before pinned
brick for brick), `glass::rose::tests` and `glass::palette::tests`.

**The original rose kept** (rose67, the user, 2026-11-23: "I liked the
original stained glass design with the rose flower. Can we keep it in
addition to the new one?"): Subject **Rose**, `glass/flower.rs`, the
Floral code of commit 43a60bb recovered from git (its drawing, colours,
specks, cut and border colours), sharing only `stained::bordered` for
the border's pieces. It ignores Period, Rose and Tracery, which the panel
shows for Floral alone. `tests_stained::the_rose_is_built_as_before`
pins it to 43a60bb's Floral builds (round, tall arched and box windows,
two sets of settings); `the_floral_roses_are_unchanged_by_the_rose` pins
the measured roses. The cathedral presets are to move under an Abstract
subject in a later round. Fixed with it: in a tall window the Floral
stem began at the rose's room and not at the rose as drawn, inside it by
the border and more, so ground parted the head from the stem
(`stained::tests::a_floral_stem_meets_its_head`); this changed Floral
tall arched windows only.

Steps 2 to 4 (not built): see brickloft-notes/stained65/handoff.md. The
user (2026-11-22): there will be no separate cathedral window form; the
lancets, tracery windows and figures of step 3 are window types under the
Stained Glass settings of a filled Arch.

### The Abstract round (abstract69, 2026-11-23)

The user judged step 1: the Paris, Chartres and York roses "look nothing
like a Rose" and look the same, the round window looks nothing like a
real cathedral rose, grisaille is liked but too uniform. The subjects are
now two families, **Abstract** (drawn by rule: Cathedral, Grisaille,
Geometric, Rose) and **Pictorial** (pictures of things: Floral until
generated pictures replace it). The family is read from the subject and
not saved; the presets and their Rose and Tracery settings are gone, and
Floral keeps the Paris layout as its head.

**Cathedral** (`glass/cathedral.rs`, shapes in `glass/tracery.rs`): "the
clover-shapes around the rim, the central shapes and the inner outline of
the larger circular main window ... a consistent outline". The first
attempt (one fixed layout, its stone 2 cells) was rejected: "variations of
which looked identical", "I was expecting something much more intricate
resembling the main cathedral window". It is now built in three layers,
agreed with the user:

1. **Geometry, not pixels.** Every opening is circles and lines, as
   signed distances (Havemann and Fellner, "Generative parametric design
   of Gothic window tracery", 2004): lights between two spokes with round,
   equilateral pointed, trefoil or twin heads (two pointed lights and a
   roundel tangent inside the arch and outside both, the rule applied
   again); vesica petals; foils whose lobes are tangent to their roundel
   and each other, radius `g sin(pi/k) / (1 + sin(pi/k))`; roundels in the
   spandrels, the largest that keep a stone clear. Each ring is folded
   into one copy, the angle taken from the mirror image on the right, so
   the rose is exactly symmetric.
2. **A grammar** (`Design`): spokes 8, 10, 12, 16 or 24; medallion
   foiled, rosette or crown (roundels round a boss); wheel or petal lights; heads; second ring
   none, lights (twice the spokes, staggered) or roundels; spandrels glass,
   roundel or trefoil; rim tangent (roundels touching both circles and
   each other, `r = R sin(pi/n) / (1 + sin(pi/n))`, trefoils in the gaps),
   chain (large roundels touching both circles, a small one between each
   two, `G + S = 2 at sin(h/2)`, `S = 0.55 G`) or arcade (small lights,
   heads outward);
   rim foil 0, 3, 4, 5 or 6. A choice a design cannot show is set to one
   value. In each block of 16 seeds a seed whose design differs from any
   earlier one of the block in fewer than two of the eight choices is
   drawn again (up to 64 times). The image judge planned for this (lead
   found as dark ridges, pieces measured) was put off to the converter's
   round (the coordinator, 2026-11-23); the grammar keeps seeds apart.
3. **Detail by size** (`plan`): stone is a lead wide (1 cell), a pane
   of glass needs 4 cells across (`LEAST_OPENING`) and a figure set into
   one, a foil's lobe, a roundel, a jewel, a light's medallion, 6
   (`LEAST_FIGURE`). Below that a part is left out, the finest first,
   never drawn smaller: foils, the spandrels' roundels and trefoils, twin
   and trefoil heads, the doubled lights, the second ring, a full rim
   (halved, and then without foils), half the spokes. `missing` lists
   them, `glass::detail_more` puts the list in the note's tooltip, and
   `glass::detail_note` says plainly that the window is too small and
   which control to set to what for it all ("Set Radius to 144 or
   more"; the user, 2026-11-23). Round forms throughout (round 3, the user: "I don't like the
   equal-size squares in the cathedral window. The whole pattern should
   use rounded forms even in the middle"): a light is one lancet, nesting
   a roundel in its head over a smaller lancet (`Nest`: the roundel 3/4
   of the half width resting on an equilateral head's springing, 0.6 in a
   semicircle, a trefoil's top lobe) where the light is long enough at
   any size (`room`, measured without the stone) and the roundel shows;
   the smaller lancet is a slot glazed with `mosaic` (roundels on a
   lattice of diamonds three quarters of the Piece size apart, whole ones
   only, the ground between leaded into concave diamonds where two
   corners are whole roundels, the rest one piece); a petal holds a
   roundel touching both sides; a twin head is used only where its
   lights are longer than twice their width (measured without stone),
   else a pointed head with a roundel. Nothing is cut across in rows. A
   foil's cusps are glass of their own. Test:
   `no_piece_of_a_cathedral_window_is_a_near_rectangle` samples the
   drawing four to a cell and finds no piece filling 85 per cent of its
   least rectangle with all four corners reached (seen to fail with rows
   restored). A piece with
   fewer than 3 cells clear of other pieces is made stone
   (`stone_slivers`). A round rose reaches the window's rim, which is its
   outer stone.

The second round (2026-11-23): the user saw the first round's bricks
"dominated by black stone and lead", the glass "irregular blobs".
Measured on one canvas (`glass::face_picture` gives the picture a build
draws, `glass::front` the bricks seen straight on), the bricks were as
dark as their sketch, 0.4 to 0.56 inside the rim: the drawing was the
heavy one (stone of 1.5, cusps of stone, parts of 3 cells that bricks can
only draw as blots), and the sketch looked lighter only because it was
drawn on a canvas without the window's rim. Now 0.23 to 0.35 at radii 30
to 90 in both (test `a_cathedral_windows_bricks_are_as_dark_as_its_sketch`).

Colour by symmetry: each colour group is a symmetry orbit (its role, its
ring, which part, and which of two in turn where the design alternates
round an unstaggered ring), preferring a colour by role from one of three
schemes, each led by deep blue and violet with ruby, gold and emerald
jewels (the user: "deep blues and violets with jewel accents", as the
reference); groups across a stone or a lead from each other are apart,
and `palette::colour_groups_in` keeps a rose's shares of the period
(`palette::rose_shares`: the 13th century blue and violet first, little
white; the 15th white and yellow). No piece has a colour of its own.

The lead's own layer: the same distances give `Picture::ridge`, how far
each place on a lattice of half cells is outside the stone and the lead.
Each line of it is a cell wide along the axis nearer its normal, not
across it (`|n.p - c| < max(|nx|, |ny|) / 2`): every cell it crosses is
then cut by one of its edges, not both, and is laid as one wedge or ramp
(a line a cell wide across is 1.41 along each axis at 45 degrees, cut
both sides in most cells, and came out as a staircase of cubes and
gaps); and two cells either side of it still have the middle of the edge
between them under it, so the lead covers every change of colour.
`forms::windowed` lays it in the slices proud of the glass, fitted with
`fit_volume`'s shapes, so curves and slopes are wedges and ramps,
stretched along a run by `Laid::finish`; the glass slice under it is
glass wherever the layer leaves a cell open, a cell of stone the glass
nearest its middle (`Picture::behind`, found straight away from the
stone's edge), so the glass shows through each wedge as the sketch shows
it. Only Cathedral has the layer; Rose and Geometric are unchanged, and
the other subjects are to follow. Sketches beside their bricks (and the
editor's renders, given a folder of them):
`editor/examples/cathedral_sketches.rs`.

On a tall filled arch (Window type `lancets`) the window is recursive
geometric tracery (`Tracery`; Havemann and Fellner 2004), as the user
asked of a real Gothic window: "the two 'parts' form mini-arches which
further divide into more arches with their own circles at the top, in a
recursive pattern". The arch (`Arch`, fitted to the canvas through its
top and the row half as wide, `arch_of`) splits into two like arches on
its springing, touching at its middle, and again, while each lancet is
13 cells across or more, up to eight; over each two a roundel touching
both their heads and the arch, `rho = (R^2 - a^2)/(2(R + R/2))` with
`a = R - w` (the halves then dropped below the springing to give the
roundel `share` of the half width: `lower_arches`, Lower arches'
height, sets the rose's, from a third at 100% to the whole half width
at 0%, 0.6 at the usual 60%; the later roundels keep 0.6); the rose
(planned at that roundel's size) in the first, a
crown of roundels or a quatrefoil in the later ones; the spandrels left
are curved triangles of glass; bars of two stones at the first split,
one below; no transom. A lancet has a border and the mosaic. `Slot` and
`cathedral::slots` give each lancet's region (its arch, border and sill
in the canvas's cells, `contains`) for a Pictorial picture to fill, one
scene across them all or one each; the rose's lights are slots in the
drawing (the smaller lancet under each roundel) but not yet in the list.
`window = rose` is the rose alone on a field of roundels on a lattice of
triangles, the ground between leaded into curved triangles.

Thickness (round 3, the user: "increasing thickness, for a stained glass
window should lead to a 'stepped' tracing"): `forms::orders` is the
slices standing proud of the glass each side (1 at the usual depth 3);
`Canvas::orders` widens the Cathedral's stone by half a cell each side
per order past the first, and `windowed` lays the `k`th slice out with
the lead's layer at `dark + (k - 1) / 2`, so each slice out holds half a
cell less of the stone and lead each side, in ramps. The window's own
frame (the form's band outside the face) is not stepped yet, nor Plain
glass (it has no lead layer). Test:
`a_thick_cathedral_windows_tracery_steps_back_in_orders`.

The original **Rose**'s blue ground was squares and rings (as at
43a60bb); the user: "They should be voronoi segments. The symmetrical
squares make it look cheap". It is now cut about points scattered one to
a square of a grid moved by the seed (`flower::cut`), and its pins were
taken again with that reason.

### The Tiffany lamp

The Tiffany lamp stays a furniture kind with its own glazing
(docs/plan/furniture.md 6.2). Laying its shade's glass by this code, as
the plan of 2026-11-18 asked, is not done: its shade is a curved surface
of rows of pieces already, and the two share their colours' alpha.

## Mode 2: handover

The user's words for the second way to build the frame: "Uses N brick
grids. Each hexagon (or other shape) is a brick grid. Each frame part is a
brick grid at a different angle. Frame parts use diagonal poles of medium
thickness. Frames at identical orientations (like at the poles) are merged
into a single grid so they are on the same grid. There is no 'diagonal
pole' brick, so it really would need to be a straight pole at a different
angle. A single microbrick [node] is fitted centre wherever poles at
different angles meet, joining them. Bricks on the same brick grid cannot
overlap, but different brick grids can." The setting is in place
(`glass::Bars::Poles`, saved as `poles`), and builds as blocks until Mode
2 is built. These notes are for whoever designs it.

- Where frame and glass are decided: `core/src/glass.rs`. `lay` picks the
  form; `sphere` builds a `Dome` (wall, sheet, rim and bars as distance
  functions) and tells each cell frame or glass by `Cell::told`; `Laid`
  holds the cells and `Laid::finish` joins them into bricks, frame and
  glass apart, with `shades` 0 and 1. `glass::fit` is called from
  `spec::build_at`, which a glazed form reaches at brick size 1.
- The dome's geometry Mode 2 needs is already there, as data:
  `tiling::Tiling::edges` is every bar as a great-circle arc between two
  places on the unit sphere. A pole goes along each edge and a node at
  each end; places are snapped to a fine grid, so the ends of edges that
  meet are equal numbers and can be gathered by `tiling::key`. The
  windows are not kept as polygons; Mode 2's panes need them, from the
  geodesic triangles (hexagons and pentagons are the triangles' duals) or
  the cube's grid cells.
- Edges of one orientation: the hexagon tiling is its own mirror image
  across x only, the octagons across x, y and x = y, so bars come in mirror
  pairs; few are parallel apart from those, and the user's "merged into a
  single grid" will mostly hold round a pole of the solid.
- One form's bricks are on one grid today. A form's own grid can be at an
  angle (`Spec::grid`, `grid_at`, `on_grid`), and `editor/src/brz.rs`
  writes each grid as a frozen `brdb::Entity` with its bricks
  (`prefab`'s `own` map, one grid per `on_grid` number). Mode 2 needs one
  form's build to carry many grids, each with its turn, its place and its
  bricks; `Built` has none of that, and the editor's drawing, the picture
  examples, joins (`blend`) and `brz` all read `Built::bricks` as one grid.
- Poles: `PB_DefaultPole` is phase 6 of the main plan; until it reaches
  `orient` and the drawing, a bar can be drawn as a long box on its grid.
- Measured in Mode 1, for comparison: hexagon domes of radius 30 and 60
  are 2,573 and 10,652 bricks, all cubes; the octagon dome of radius 30
  2,838. In Mode 1 each is one grid.

## Open questions

1. When the arch's pillars are built, is a column offered with glass, and
   is a plinth under a glazed wall plain frame?
