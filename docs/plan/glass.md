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
is the wall, and the pane a thin sheet at its middle.

The user's second example, `Circular Window.brz`, is a round window 38
microbricks by 36 in a wall 10 deep: a ring of single-microbrick wedges in
dark grey, roughly 20 across, a cross of bars through the middle, a round
boss at the centre (a pole brick 4 across), and brown and tan bricks
filling the corners outside the ring. It has no glass bricks; its
openings are empty. It is the user's picture of a rose window, and it
suggests rings and spokes for glass on a Circle, which this design does
not yet do (see the open questions).

The file first named as the example, `Examples/Clipboard_2026-11-18_07-36-35.brz`,
holds green flowers, ferns and branches and no window. It is the same
size as `New Examples/Creeping Vine.brz` and is a plant.

## The settings and their limits

A glazed form carries four settings. They are saved as one line, `glass
= pane,frame,corners,transparency`, written only for a form that has
glass, so that the save of any other form is the text it was before.

| Setting | Range | Starts at | Why these limits |
|---|---|---|---|
| Pane size | 6 to 64 microbricks | 16 | Below 6 a hexagon's corners are a microbrick apart and a cell cannot show them. Above 64 a pane is a wall of glass with a frame at its edge. 16 gives a dome of radius 30 about forty panes. |
| Frame width | 1 to 4 microbricks, at least 2 on a curve | 2 | One microbrick reads on a flat face, as the user's rails do. On a curve a bar runs at any angle to the grid, and a band of cells one wide breaks into cells touching only at their corners. Past 4 the frame is more than the glass. |
| Corners, on a dome | 6 or 8 | 6 | Hexagons with twelve pentagons, or octagons with small squares. |
| Transparency | 0 to 100% | 80% | 80% is intensity 2, the user's own panes. |

The pane size is the width of glass between two bars. On a face, a band
or a dome the panes are made alike, to a microbrick, and as near the
asked size as a whole number of them allows; the count is then held so
that no pane is narrower than 6 or wider than 64.

The game writes a material's intensity from 0 to 10, and nobody has
checked which way it runs on glass. The slider writes intensity
(100 - transparency) / 10, rounded, so 100% is 0 and 0% is 10: a low
intensity is taken to be the clearer, because the user's windows are at
2. One constant, `glass::CLEARER_AT_HIGHER`, turns the slider round if
the game shows the opposite.

## How each form is glazed

Every form is glazed by one method. Each cell of the form's box is first
told frame or pane by where its middle lies: within half a bar of a line
of the frame, or at the rim of a dome, it is frame. A frame cell is then
fitted against the whole wall, and a pane cell against a thin sheet at
the middle of the wall, with the 30 unit shapes and the scoring that
`fit_volume` uses. Last, the frame's cells are joined into bricks among
themselves, and the glass's among themselves, so that no brick is half
glass. A cell belongs to one part and is fitted once, so frame and glass
never overlap.

The frame is the form's wall at its Thickness, and the pane is 2
microbricks thick on a curve and 1 or 2 on a box (whichever puts it at
the middle). A frame therefore stands proud of the glass only where the
wall is thicker than the pane, so choosing Glass in the panel raises the
Thickness to 4 on a sphere or an arch and 3 on a box.

### A sphere or a dome

A sphere becomes a geodesic dome. Its bars are the edges of a Goldberg
polyhedron, the shape of a football: the points of an icosahedron whose
twenty triangles are each cut into smaller ones, pushed out onto the
sphere, each with the cell of the surface nearer to it than to any other
point. Where five triangles meet the cell is a pentagon, and everywhere
else a hexagon. The icosahedron stands on a corner, so a pentagon crowns
the dome and the frame is its own mirror image across x.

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

A dome or a segment has a bar round its flat rim, as a greenhouse dome
stands on a ring. The flat cut is put on a lattice plane, as the plain
dome's is, so the bottom row of cells is whole.

A filled sphere is glazed as a shell too, its wall the Thickness through,
because a solid ball with glass on its skin would read as a ball.

### An arch

An arch becomes a greenhouse. The arch is its flat band pushed through
its depth. The ribs are slices of the whole band across the depth, one at
each end and others evenly between. The purlins are bars across the band
at even steps of length along its middle, one at each foot and others
between. Between them the glass is a sheet 2 thick at the middle of the
band. An arch too shallow for a pane between its end ribs has no ribs and
is glazed along its curve alone; a band too short for a pane between its
feet is all frame. A filled arch, an arch built as a round tube and an
arch of hedge are built plain, because none of them has a band to glaze.

### A box

A box becomes a window grid. A box with room inside it (not filled, and
longer along every side than twice its Thickness) is a glass room: each
of its six walls has a frame round its edge and bars across both ways,
with the pane at the middle of the wall's depth. A cell in two walls at
once is on an edge of the box and is frame. Any other box, a solid one
or one too thin for a room, is one window through its shortest length,
the axis the plain cube lays a pattern through.

The user's greenhouse is built from three forms: two thin boxes for the
side walls and a triangular arch for the roof, all with panes of 30 and a
frame of 3. The walls come out as one pane 33 tall per bay where the
user has two of 18, because one pane size serves both directions of a
face (see the open questions).

## How detail scales with size

On a sphere of radius `R`, the middles of neighbouring panes are
`R * atan(2) / f` apart over the surface at frequency `f`, so the
frequency is the nearest whole number to `R * atan(2) / (pane + frame)`,
held to the pane limits. At frequency 1 the dome is twelve pentagons. A
sphere whose fewest panes would be narrower than 6 is plain glass, with a
bar only at a dome's rim: with the usual settings, a radius under about
7. The frequency stops at 63, which is 39,692 panes on a whole sphere.

The bricks grow with the area of the wall, not with the number of panes.
A dome of radius 30 is about 7,200 bricks and one of radius 60 about
30,000, against 2,248 for the plain dome of radius 60, because a sheet at
an angle to the grid is fitted a cell at a time and joins into few long
bricks. Both build in about a tenth of a second on this machine. Glass is
laid at single microbricks whatever Brick size and Brick budget say,
because a bar two microbricks wide has no coarser form.

On an arch the purlins follow the band's length and the ribs its depth,
each counted as a face's bars are. On a box each face is counted along
its own two sides, and the bars of neighbouring faces meet at the edge,
since both are counted from the same length.

## The tests

The tests are in [core/src/glass/tests.rs](../../core/src/glass/tests.rs),
with one each in `editor/src/brz.rs` and `editor/src/mcp.rs`.

| Test | What it would catch |
|---|---|
| `a_glazed_forms_panes_are_glass_and_its_frame_is_not` (brz) | A pane written as plastic, a bar written as glass, or the wrong intensity, on a dome, a dome turned on its side, a greenhouse and a room |
| `every_brick_is_frame_or_glass_and_both_are_there` | A brick with no part, a form all frame or all glass, two bricks in one cell |
| `a_window_has_its_pane_at_the_middle_of_a_frame_through_its_depth` | A pane off the middle of the wall, or a bar short of the wall's depth |
| `panes_are_within_the_limits` | A pane narrower than 6 or wider than 64 at any length from 3 to 400 with every bar width, panes of unequal width, bars that are not their own mirror image |
| `a_dome_is_closed_and_has_a_pane_at_the_top` | A hole in the dome in any of 400 directions, a frame in pieces, no pane at the top, for both hexagons and octagons |
| `a_small_sphere_is_plain_glass` | A frame on a sphere too small for one |
| `a_symmetric_form_is_glazed_symmetrically` | Bricks that are not their own mirror image on a sphere, a dome, an octagon dome, a room, a window and a greenhouse |
| `glazing_is_the_same_every_time_and_on_any_number_of_threads` | Bricks that depend on the run or the number of threads |
| `glass_on_another_form_changes_nothing` | A circle given glass built differently from one without |
| `glass_is_saved_and_read_back` | A setting lost or moved in a save, a value out of range kept, a save of a form with no glass changed |
| `transparency_maps_to_intensity` | The slider mapped otherwise than this page says, in either direction of the constant |
| `a_dome_is_glazed_when_asked_and_its_glass_is_told_back` (mcp) | Glass not offered or not told back over MCP, the wrong colours, glass not taken off by `none` |

Two of these failed on the first build and found real faults. The
symmetry test found that an even number of panes in an odd length put the
middle bar half a cell to one side; such a length now takes an odd number
of panes. The dome test found four frame cells standing apart at the
rim, where the cut through the middle of a row of cells left half cells;
the cut now goes to a lattice plane as the plain dome's does.

## Open questions

1. Which way does the game's glass intensity run? The slider assumes a
   low intensity is clearer. One look at panes at 0 and at 10 in the game
   settles it, and `glass::CLEARER_AT_HIGHER` turns the slider round.
2. Should a pane have a width and a height of its own? The user's walls
   have panes 30 long and 18 tall; one pane size gives square panes on a
   flat face.
3. Should posts and rails differ? The user's posts are 3 wide and the
   rails 1. Glass has one bar width.
4. Should Glass be offered on a Circle, as rings and spokes after the
   round window? The example has no glass in it, so its panes, and
   whether the ring is one bar or two, are for the user to say.
5. Should a glass room's floor be glass? All six faces of a box with room
   inside are glazed now; a greenhouse would stand on a solid floor.
6. Is the brick count of a large dome acceptable? A dome of radius 60 is
   about 30,000 bricks. Fitting each pane as one flat sloped facet would
   cut that, at the cost of a fitter of its own.
7. Should a greenhouse with upright walls and a pitched roof be one form?
   The user's example is three forms in Brickloft.
8. The editor draws panes in their colour and not see-through; the
   pictures of the examples draw them see-through. Should the editor's
   view do the same?
