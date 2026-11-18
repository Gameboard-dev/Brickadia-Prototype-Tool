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

A glazed form carries six settings, saved as one line, `glass =
width,height,post,rail,corners,transparency`, written only for a form
that has glass, so that the save of any other form is the text it was
before. Posts are the upright bars, so a pane's width is the space
between two posts; rails are the bars across, so its height is the space
between two rails.

| Setting | Range | Starts at | Why these limits |
|---|---|---|---|
| Pane width and height | 6 to 64 microbricks each | 16 and 16 | Below 6 a hexagon's corners are a microbrick apart and a cell cannot show them. Above 64 a pane is a wall of glass with a frame at its edge. 16 gives a dome of radius 30 about forty panes. A dome takes the width alone. |
| Post and rail width | 1 to 4 microbricks each, at least 2 at an angle to the grid | 2 and 2 | One microbrick reads on a flat face, as the user's rails do. At an angle a band of cells one wide breaks into cells touching only at their corners. Past 4 the frame is more than the glass. |
| Corners, on a dome | 6 or 8 | 6 | Hexagons with twelve pentagons, or octagons with small squares. |
| Transparency | 0 to 100% | 80% | The game's intensity, a tenth of this. |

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
which is the glass's; and the bars. A cell well inside a bar is fitted
against the wall and a cell well clear of every bar against the sheet,
each with the 30 unit shapes and the scoring that `fit_volume` uses. A
cell near the side of a bar is fitted against frame and glass together,
so the bar's side slopes down to the glass with ramps and corner pieces,
and the cell is whichever of the two fills more of it. Last, the frame's
cells are joined into bricks among themselves, and the glass's among
themselves, so that no brick is half glass.

The user asked for this after seeing the first pictures: "whether the
framing could use ramps and corner wedges to make it smoother and less
stepped, without significantly worsening the form or making the
edges/framing too much thicker". At first each cell was told frame or
glass by its middle and fitted whole to its part, so the side of every
bar was a staircase. The two ways were measured on the same domes against
frame and glass as they would be built exactly:

| Dome | Bricks, stepped / sloped | Samples wrong near a bar's side | Elsewhere | Frame volume, stepped / sloped / exact |
|---|---|---|---|---|
| hexagons, radius 30 | 7,167 / 7,876 | 933 / 734 | 527 / 530 | 5,626 / 5,697 / 5,676 |
| hexagons, radius 60 | 29,703 / 32,485 | 3,677 / 2,897 | 2,298 / 2,319 | 20,605 / 20,788 / 20,828 |
| octagons, radius 30 | 7,258 / 8,474 | 1,152 / 930 | 426 / 424 | 7,102 / 7,299 / 7,132 |

So the sloped sides are a fifth closer where a bar meets its pane, the
rest of the form is unchanged, and the bars are as wide as before: the
frame is within 3% of its exact volume either way. It costs a tenth more
bricks on a hexagon dome and a sixth more on an octagon dome. A fifth is
about what unit pieces can gain, since a cell slopes a bar's side at 45
degrees and no other angle except where a ramp is stretched. The
greenhouse went from 525 bricks to 537, and a box has no sloping bar.

The frame is the form's wall at its Thickness (a circle's at its Depth),
and the pane is 2 microbricks thick on a curve and 1 or 2 on a box or a
circle (whichever puts it at the middle). A frame therefore stands proud
of the glass only where the wall is thicker than the pane, so choosing
Glass in the panel raises the Thickness to 4 on a sphere or an arch and 3
on a box, and a circle's Depth to 3.

### A sphere or a dome

A sphere becomes a geodesic dome. Its bars are the edges of a Goldberg
polyhedron, the shape of a football: the points of an icosahedron whose
twenty triangles are each cut into smaller ones, pushed out onto the
sphere, each with the cell of the surface nearer to it than to any other
point. Where five triangles meet the cell is a pentagon, and everywhere
else a hexagon. The icosahedron stands on a corner, so a pentagon crowns
the dome and the frame is its own mirror image across x. The bars are
posts; the rim of a dome or a segment is a rail.

The other choice, eight corners, lays the dome out on a cube pushed onto
the sphere: each face is cut into cells of equal angle, each cell an
octagon, with a small square where four meet and a triangle at each of
the cube's eight corners. An octagon crowns the dome.

Hexagons are the usual choice, because their panes are more alike. The
geodesic dome's panes are one shape, and their middles are spaced
evenly to within 8% at frequency 2 and 22% at frequency 4, which are the
frequencies of domes of radius 30 and 60 with the usual settings (36% at
frequency 8). The twelve pentagons are hardly told from the hexagons.
The octagon dome has panes of two sizes, and its squares are small: at
radius 30 with panes of 16 an octagon's cell is about 16 microbricks
across and a square about 6.5, which leaves about 4 of glass inside a
bar of 2. In bricks the squares read as dots between the octagons.

A dome or a segment has a rail round its flat rim, as a greenhouse dome
stands on a ring. The flat cut is put on a lattice plane, as the plain
dome's is, so the bottom row of cells is whole. A filled sphere is glazed
as a shell too, its wall the Thickness through, because a solid ball with
glass on its skin would read as a ball.

### A small dome

The user did not like the first small dome, of radius 7, "because it has
no frame": a dome too small for panes of 6 between its bars was built as
plain glass with a frame only at its rim. Now a dome always has a frame,
and one too small for panes of 6 has the fewest panes a dome can have,
smaller than 6. That leaves two shapes for a small dome, drawn at radius
5, 7 and 10 for the user to choose between:

- hexagons at frequency 1: twelve pentagons, a dodecahedron, a pentagon
  at the top and five round it;
- octagons one to a face: a cube with its corners cut off, an octagon at
  the top, four round it and a triangle at each corner.

Both have bars 2 wide, the narrowest that hold together on a curve. My
recommendation is the hexagons, the dome's usual layout carried down to
its fewest panes: at radius 7 its panes are about 6 across between bars
and its top is one pentagon, where the octagon dome at that size has
triangles of one or two cells of glass. Whichever the user chooses can be
made the rule below a size.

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
| `a_dome_is_closed_and_has_a_pane_at_the_top` | A hole in the dome in any of 400 directions, a frame in pieces, no pane at the top, for both hexagons and octagons |
| `a_domes_bars_have_sloped_sides_and_keep_their_width` | Bar sides stepped by whole cells again, or a frame more than a twentieth off its exact volume |
| `sloped_bar_sides_are_closer_and_change_nothing_else` | Sloping the bars' sides that leaves them no closer, or changes the form away from the bars |
| `a_glass_room_has_a_floor_of_frame` | Glass in a room's floor, or none in its roof |
| `a_round_window_has_a_boss_and_spokes` | A round window without its boss or its cross of spokes, or without glass |
| `a_small_sphere_still_has_a_frame` | A small dome with no frame above its rim, at radius 5, 7 and 10, both layouts |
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
through. And after seeing the pictures: the domes look good, the bars'
sides are to slope, and a small dome must have a frame.

## Open questions

1. Which layout does the user want for a small dome: hexagons (twelve
   pentagons) or octagons one to a face? The pictures are at radius 5, 7
   and 10.
2. Is a round window's look right: one boss, rings from the pane height,
   spokes doubling outwards? The pictures are at radius 10, 20 and 40.
3. Should a greenhouse with upright walls and a pitched roof be one form?
   The user's example is three forms in Brickloft.

Later work: fitting each pane as one flat sloped facet would cut a large
dome's bricks several times over, at the cost of a fitter of its own.
