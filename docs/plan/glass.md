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

A glazed form carries seven settings, saved as one line, `glass =
width,height,post,rail,corners,frame,floor`, written only for a form
that has glass, so that the save of any other form is the text it was
before. Posts are the upright bars, so a pane's width is the space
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

## Stained glass (planned)

The user asked on 2026-11-18 for stained glass to be a mode of the Glass
texture, not the furniture window the plan had. A **Glass** drop-down
offers **Plain** (as built) and **Stained**. Every glazed form gains it: a
round window becomes a rose window, a box's faces stained panels, a dome a
stained-glass ceiling, a greenhouse a stained arcade. The furniture kind
"Stained-glass window" is dropped from phase 7.

### Lead round each piece, as real stained glass

In stained glass the lead runs round each piece of glass, wherever two
colours meet, and is not a grid laid over the colours. The user chose this
over a grid. A stained form is therefore laid in two steps: first a
picture of coloured regions on the form's face, then lead a cell or two
wide along every edge between two regions and round the form's rim. The
bar and pane sizes of plain glass set the lead's width and the smallest
piece; the Mode 1 rule (each cell lead or glass by its middle) holds.

### A subject where the face is flat; a mosaic where it is curved

The user ruled that stained glass has a subject, a picture, wherever the
face is flat, and that a curved face cannot carry one and falls back to a
mosaic.

| Face | Stained glass |
|---|---|
| A box's faces, a round window (Circle), the filled arch window | a **subject** |
| A dome, a sphere, a greenhouse's curved roof | a **mosaic** |

- **Mosaic:** irregular pieces of glass (a Voronoi division of the face,
  as the stepping-stones pattern divides the ground, sized from the pane
  size), each one colour drawn by the seed from the form's set. It needs
  no picture, so it can be built in phase 7.
- **Subject:** a picture reduced to the form's colours, each region of one
  colour a piece of glass, the lead along their edges. The picture comes
  from a picture file the user gives (as the paintings from picture
  files, phase 7), or from a prompt to the local image model (phase 9),
  with random preset prompts as the paintings have, so that a flat stained
  form always has a subject. Until phase 9, a flat stained form given no
  picture uses the mosaic.
- **Size:** the old plan's tiers stay as a floor on the detail. A window
  too small for its subject to read, under about 12 cells across, is one
  colour a pane; the subject is drawn from about 24 across.

### Colours

Stained starts in a jewel set: ruby, cobalt, emerald and amber glass, with
dark grey lead. More sets come with the seed, as for every texture.

### The arched window

The tall window with a square lower part and an arched head is a filled
shape, which the Arch form, a band, is not. It comes from two planned
changes to the Arch: its legs to the floor (architecture.md Part 2) and a
**Filled** setting that fills the area between the legs and under the
curve. A filled, glazed arch with legs is then the arched window, its head
built by the Arch's own code as the user asked, and in Stained mode it has
a subject. Both changes are phase 7.

### The Tiffany lamp

The Tiffany lamp stays a furniture kind, but its shade's glass is laid by
the same stained-glass code, as a mosaic on its curved shade, so the two
look alike.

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
