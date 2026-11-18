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
width,height,post,rail,corners,transparency,frame`, written only for a form
that has glass, so that the save of any other form is the text it was
before. Posts are the upright bars, so a pane's width is the space
between two posts; rails are the bars across, so its height is the space
between two rails.

| Setting | Range | Starts at | Why these limits |
|---|---|---|---|
| Pane width and height | 6 to 64 microbricks each | 16 and 16 | Below 6 a hexagon's corners are a microbrick apart and a cell cannot show them. Above 64 a pane is a wall of glass with a frame at its edge. 16 gives a dome of radius 30 about forty panes. A dome takes the width alone. |
| Post and rail width | 1 to 4 microbricks each, at least 2 at an angle to the grid | 2 and 2 | One microbrick reads on a flat face, as the user's rails do. At an angle a band of cells one wide breaks into cells touching only at their corners. Past 4 the frame is more than the glass. |
| Corners per window, on a dome | 3 to 8, a most | 6 | Each number its own tiling: triangles, squares, pentagons, hexagons with twelve pentagons, octagons with squares. 7 has no tiling and is 6. A smaller dome steps down to fewer. |
| Transparency | 0 to 100% | 80% | The game's intensity, a tenth of this. |
| Frame | `blocks` or `poles` | `blocks` | Blocks are the form's own microbricks. Poles are Mode 2, designed below and not built: until they are, a frame asked for as poles is built as blocks. |

The panes along a face, a band or a dome are made alike, to a microbrick,
and as near the asked size as a whole number of them allows; the count is
then held so that no pane is narrower than 6 or wider than 64, except on
a dome too small for even its fewest panes to be 6.

The game writes a material's intensity from 0 to 10. The user, who has
looked in the game, says 0 is fully opaque and 10 fully transparent, so
the slider writes intensity transparency / 10, rounded: 80% is 8. One
constant, `glass::CLEARER_AT_HIGHER`, turns the slider round if that is
ever found to be otherwise.

## How each form is glazed

Every form is fitted by one method. Three distance functions describe it:
the wall, which is the frame's; a thin sheet at the middle of the wall,
which is the glass's; and the bars. Each cell of the form's box is told
frame or glass by where its middle lies, and is then fitted against the
wall or the sheet with the 30 unit shapes and the scoring that
`fit_volume` uses. The frame's cells are then joined into bricks among
themselves, and the glass's among themselves, so that no brick is half
glass. So the side of a bar is a step of whole cells: the frame is
blocks. It follows the form's own curved faces, inside and out, with
sloped pieces, since a frame cell is fitted against the curved wall; the
first version did the same.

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
Mode 1, Blocks, is the frame as first built, on every form: no bar, rib,
purlin, rim, ring, spoke or boss has a sloped side.

The frame is the form's wall at its Thickness (a circle's at its Depth),
and the pane is 2 microbricks thick on a curve and 1 or 2 on a box or a
circle (whichever puts it at the middle). A frame therefore stands proud
of the glass only where the wall is thicker than the pane, so choosing
Glass in the panel raises the Thickness to 4 on a sphere or an arch and 3
on a box, and a circle's Depth to 3.

### A sphere or a dome: windows of 3 to 8 corners

The user asked for "a slider for 'corners per window' which moves from 3
upward to maximum 8", and that "decreasing the dome size beyond a certain
extent switches the number of corners for each 'window' of the dome
down". Each number of corners is its own tiling of the sphere
([core/src/glass/tiling.rs](../../core/src/glass/tiling.rs)), kept as the
edges of its windows:

| Corners | The tiling | Its fewest windows |
|---|---|---|
| 3 | triangles: a tetrahedron, an octahedron, or an icosahedron whose faces are cut into smaller triangles, whichever has its windows nearest the asked width | 4 |
| 4 | squares: a cube whose faces are cut into a grid of equal angles | 6 |
| 5 | pentagons: the dodecahedron | 12 |
| 6 | hexagons with the twelve pentagons a sphere tiled so must have, the geodesic dome's own layout | 12 pentagons and 30 hexagons |
| 8 | octagons with a small square where four meet and a triangle at each of the cube's eight corners | 6 octagons and 8 triangles |

Seven has no tiling of a sphere: no pattern of heptagons, alone or with a
few of another shape, closes round a sphere. So 7 is treated as 6. The
slider keeps its seven steps and the panel says "6 corners at this size"
under it; skipping the value would make the slider jump, and a mixed
tiling of heptagons would not read as a pattern at all.

Hexagons are the usual choice. Their windows are one shape, spaced
evenly to within 8% at frequency 2 and 22% at frequency 4, the
frequencies of domes of radius 30 and 60 with the usual settings. The
octagon dome's squares are small: at radius 30 a square is about 6.5
microbricks across, about 4 of glass inside a bar of 2.

The corners asked for are a most. A dome takes the most corners, of 8,
6, 5, 4 and 3 and no more than asked, whose smallest window at the
fewest windows its tiling can have is still 6 across between its bars.
With posts of 2:

| Radius | Corners, asked for 8 | Asked for 6, the usual |
|---|---|---|
| 21.3 and over | 8 | 6 |
| 14.5 to 21.3 | 6 | 6 |
| 7.2 to 14.5 | 5 | 5 |
| 5.1 to 7.2 | 4 | 4 |
| under 5.1 | 3 | 3 |

This also answers the small-dome question of the last round: a small
dome steps down through pentagons and squares to triangles, and the
smallest domes are a tetrahedron's four triangles, always framed. The
user disliked the old small dome "because it has no frame"; every dome
now has one. The panel shows the number used under the slider when it is
fewer than asked, and MCP tells it as `glass_corners_used`.

The tilings with a corner of their solid straight up (triangles,
pentagons, hexagons) are their own mirror image across x, and those laid
on a cube (squares, octagons) across x and y. A window crowns every dome
but a triangle dome, whose top is a corner where bars meet.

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

### A box

A box becomes a window grid. A box with room inside it (not filled, and
longer along every side than twice its Thickness) is a glass room: each
of its walls and its roof has a frame round its edge and bars across both
ways, with the pane at the middle of the wall's depth, and it stands on a
floor of frame, as the user asked. Along x and y the bars are posts, and
along z rails, so a wall's panes are as wide and as tall as asked and the
roof's are the width both ways. A cell in two walls at once is on an edge
of the box and is frame. Any other box, a solid one or one too thin for a
room, is one window through its shortest length, the axis the plain cube
lays a pattern through.

The user's greenhouse is rebuilt from three forms: two thin boxes for the
side walls, with panes 30 wide and 18 tall, posts of 3 and rails of 1,
and a triangular arch for the roof, with panes 30 along its depth and 20
up its slope. Its walls come out as the user's do: nine bays of two rows
of panes 18 tall.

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
A dome of radius 30 is about 7,900 bricks and one of radius 60 about
32,000, against 2,248 for the plain dome of radius 60, because a sheet at
an angle to the grid is fitted a cell at a time and joins into few long
bricks. The user accepts that for now. Both build in about a tenth of a
second. Glass is laid at single microbricks whatever Brick size and Brick
budget say, because a bar two microbricks wide has no coarser form.

On an arch the purlins follow the band's length and the ribs its depth,
each counted as a face's bars are. On a box each face is counted along
its own two sides, and the bars of neighbouring faces meet at the edge,
since both are counted from the same length. A round window of radius 10
with the usual settings is mostly frame: the boss, one ring, a cross of
spokes and the rim; at radius 20 it has eight spokes, and at 40 two rings
of panes.

## The tests

The tests are in [core/src/glass/tests.rs](../../core/src/glass/tests.rs),
with one each in `editor/src/brz.rs` and `editor/src/mcp.rs`.

| Test | What it would catch |
|---|---|
| `a_glazed_forms_panes_are_glass_and_its_frame_is_not` (brz) | A pane written as plastic, a bar written as glass, or the wrong intensity, on a dome, a dome turned on its side, a greenhouse and a room |
| `every_brick_is_frame_or_glass_and_both_are_there` | A brick with no part, a form all frame or all glass, two bricks in one cell, on every form |
| `a_window_has_its_pane_at_the_middle_of_a_frame_through_its_depth` | A pane off the middle of the wall, or a bar short of the wall's depth |
| `panes_are_within_the_limits` | A pane narrower than 6 or wider than 64 at any length from 3 to 400 with every bar width, panes of unequal width, bars that are not their own mirror image |
| `a_window_has_panes_and_bars_of_the_sizes_asked` | Pane width and height swapped or ignored |
| `a_dome_is_closed_and_has_a_pane_at_the_top` | A hole in the dome in any of 400 directions, a frame in pieces, no window at the top, for 3, 4, 5, 6 and 8 corners |
| `a_domes_bars_keep_their_width` | A frame more than a twentieth off its exact volume, for every number of corners |
| `each_number_of_corners_is_its_own_tiling` | A tiling with the wrong edges: the tetrahedron's 6, the cube's 12, the dodecahedron's 30, the 120 of hexagons at frequency 2, the truncated cube's 36, and finer |
| `a_smaller_dome_has_windows_of_fewer_corners` | The step-down at the wrong sizes, 7 not taken as 6, or the number used not told |
| `a_glass_room_has_a_floor_of_frame` | Glass in a room's floor, or none in its roof |
| `a_round_window_has_a_boss_and_spokes` | A round window without its boss or its cross of spokes, or without glass |
| `a_small_sphere_still_has_a_frame` | A small dome with no frame above its rim, at radius 4.5 to 10 |
| `a_symmetric_form_is_glazed_symmetrically` | Bricks that are not their own mirror image on a sphere, a dome, an octagon dome, a room, a window, a greenhouse and a round window |
| `glazing_is_the_same_every_time_and_on_any_number_of_threads` | Bricks that depend on the run or the number of threads |
| `glass_on_another_form_changes_nothing` | A curve given glass built differently from one without |
| `glass_is_saved_and_read_back` | A setting lost or moved in a save, a value out of range kept, a save of a form with no glass changed |
| `transparency_maps_to_intensity` | The slider mapped otherwise than this page says, in either direction of the constant |
| `a_dome_is_glazed_when_asked_and_its_glass_is_told_back` (mcp) | Glass not offered or not told back over MCP, the wrong colours, the glass not drawn seen through, glass not taken off by `none` |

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
windows have from 3 to 8 corners, fewer on a smaller dome.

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
  across x only, the cube tilings across x and y, so bars come in mirror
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
- Measured in Mode 1, for comparison: hexagon domes of radius 10, 30 and
  60 are about 700, 7,200 and 30,000 bricks; the octagon dome of radius 30
  about 7,300. In Mode 1 each is one grid.

## Open questions

1. Is 7 corners taken as 6 acceptable, or should the slider skip 7?
2. Are the step-down sizes right? With posts of 2 a dome has pentagons
   below a radius of 14.5, squares below 7.2 and triangles below 5.1.
3. Is a round window's look right: one boss, rings from the pane height,
   spokes doubling outwards? The pictures are at radius 10, 20 and 40.
4. Should a greenhouse with upright walls and a pitched roof be one form?
   The user's example is three forms in Brickloft.

Later work: fitting each pane as one flat sloped facet would cut a large
dome's bricks several times over, at the cost of a fitter of its own.
