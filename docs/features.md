# Features

Everything the editor does, and how to do it. For how the bricks are chosen,
see [algorithm.md](algorithm.md).

Sizes are in **microbricks** throughout. One microbrick is a fifth of a stud
and two of the game's positional units, so half steps are single units.

## The window

<img src="images/window.png" width="700" alt="The editor's window: the settings panel on the left and an arch in the 3D view, with its dots, rulers, arrows and rings">

A 3D view of the bricks, with a panel down the left side and a bar of
bricks to place across the top of the view (see
[Placing bricks](#placing-bricks)). The form being
edited is drawn in its colours with its **dots**; other forms are drawn a
little darker. Each setting in the panel has a small **?** at the end of
its line. Rest the pointer anywhere on that line (the setting's name, its
control or the **?**) and a tooltip says what the setting does, with its
unit or range where that helps. On a line of several buttons, each button
says what it does and the **?** explains the line.

| Dot | What it is |
|---|---|
| Yellow | one of the form's own points |
| Light blue | a size: a radius, or an arch's height |
| Orange | a touch of a lawn's brush (see [Landscape](#landscape)) |

At the form being edited are three **arrows**, and round the middle of its
grid three **rings**, red for x, green for y and blue for z (see [Grids](#grids)). They
are drawn a tenth the size of what is on the grid. The **Show** boxes at the
top of the panel switch the rulers, the rings, the arrows and the form's dots on
and off, each on its own. Anything hidden cannot be taken hold of either.

**Tooltips**, under the **Show** boxes, switches the tooltips and the **?**
marks off and on. The choice is kept on this computer from one run to the
next, in a small text file called `settings` in `%LOCALAPPDATA%\brickloft`
on Windows, or in `$XDG_CONFIG_HOME/brickloft` (usually
`~/.config/brickloft`) on macOS and Linux. Each line of the file is one
setting, such as `tooltips = off`. If the file cannot be read, the tooltips
are on; if it cannot be written, the switch still holds until the editor
closes. The browser page keeps the same choice in the page's own storage.
**Most cells in one form** is kept the same way, as `most_cells = 32000000`
(see [Fit and brick count](#fit-and-brick-count)).

**Rest in the background**, under **Tooltips**, stops the editor drawing
while its window is not the one in use: another window has the focus, or
it is minimised. It is off unless you tick it, and kept on this computer
as `rest_in_background = on`. While it rests, the graphics card draws
nothing: no view, no panel and no shadows. Everything else goes on,
fifteen times a second instead of at the screen's rate. Claude's calls
are answered, forms built behind the window and a landscape's plants
arrive, progress bars advance, and copies, saves and reports are written.
A GIF being recorded is still drawn at its full rate, and a screenshot or
a picture Claude asks for is drawn when it is asked for. When the window
is back in front it draws at once. `--rest-in-background` at launch turns
it on for that run ([development.md](development.md)). A hidden editor
rests only when given that word, never because of the value kept. The
browser page has no such setting, because the browser already stops
drawing a tab that is not shown. [performance.md](performance.md#resting-in-the-background)
has what it saves.

Every drop-down list is in alphabetical order, with **Random** and
**None** first where a list has them. Lists of sizes and counts (a
recording's size and rate, a maze's **Cells double**, a chandelier's arms, a bed's pillows) keep the order of their sizes or
counts instead. A plant is chosen in two lists, **Category** and then
**Kind**, both alphabetical, and the furniture list's groups are
alphabetical too, with their kinds in alphabetical order within each
group (the user, 2026-11-18).

**Let Claude drive the editor**, also at the top of the panel, lets Claude
build and change forms while you watch (see [mcp.md](mcp.md)). It is off
until you tick it.

<img src="images/rulers-and-gizmo.png" width="700" alt="An arch with rulers along each axis and, at its middle, the arrows that move its grid and the rings that turn it">

## Progress bars

Work that takes more than a moment shows a progress bar at the top right
of the view, under the bar of bricks to place. The bar names the work,
its stage and how far it has got, for example "Building the oak:
fitting, 40%". The user asked for this on 2026-11-18: "Any operation that
could be expensive should bring up a progress bar."

A bar appears only once its work has run for a quarter of a second, so
the quick edits that make up most of the work never flash one. It lies
over the view, so the panel does not move when it comes and goes. Where
the work cannot measure how far it has got, a block moves back and forth
along the bar in place of a filling. When two pieces of work run at once,
the one that has run longer has the bar.

| Work | When it is slow | What fills the bar | What Cancel does |
|---|---|---|---|
| Building the form being edited | A tree a few times its usual size, a large mesh, sphere or maze: seconds | Each stage of the build (shaping, fitting, measuring, texturing, colouring), by the pieces of work each is shared out in | Stops the build and puts the form back as its bricks on screen show it |
| Building the plants of a landscape | Randomize on a large lawn: a second or two for a usual lawn's plants, about 17 seconds for 4 million bricks of them | The plants built, and how far those being built have got | Stops at once: the ground and the plants built so far stay, the rest are left out, and one Ctrl + Z still takes back the whole Randomize |
| Joining forms | A sphere joined into a large tree's crown: several seconds | The joins fitted afresh, then the room given up, cell by cell | No Cancel |
| Finding the best fit | A large form, which is built once for each value tried | The values tried, out of the most there can be | Stops the search; the form is as it was |
| Opening a mesh file | A large file: a quarter of a second for 10 MB | Not measured: a moving block | Stops; nothing is added, and the file is not copied into the imports folder unless it had got that far |
| Writing a report | A large form, which the report builds and measures again: about a second for a tree three times its usual size | The build | Stops; no report is written |
| Copying to the clipboard | A large workspace: 80 milliseconds for 150,000 bricks | Not measured: a moving block | Stops before the clipboard is touched |
| Saving as a world | A large workspace: half a second for 113,000 bricks | Not measured: a moving block | Stops; nothing is left in the worlds folder, and a world being replaced is kept |

A form that is slow to build is built behind the window, and the view
goes on drawing its old bricks until the new ones are ready. A change
made while a build runs waits for it and is built next. **Cancel** stops
the build under way and puts the form back to what the bricks on screen
are of, with the colours and place it had then, so every change made
since those bricks were built is taken back at once. The change is not
kept as a step to undo, because Ctrl + Y would then build it all again.
Keeping the change unbuilt was the other choice, and it left the panel
showing one size while the view showed another.

A form that has been quick to build can become slow at a stroke, for
example when a size of 25,000 is typed where it was 100. Its build is
then handed to another thread too. The window waits a twentieth of a
second for it, so that a quick build appears in the frame it was asked
in, and a slower one goes on behind the window with its bar.

Choosing another form while the one being edited is still being built
sets that form down with the bricks it had. Its new bricks come behind
the window, under a bar of their own ("Building the plants (1 of 1)" for
a plant). Before this change the build was finished at once, with the
window held and no bar.

Two joined forms are put together behind the window too. Until the join
is ready, each form is drawn with its own bricks, as joined forms are
while one of them is dragged, and the join appears when it is ready. A
copy or a save waits for the join, so what is copied or saved is
joined. A join has no Cancel, because the change that caused it was a
form moved into another, and Ctrl + Z takes that back.

Some work still holds the window with no bar:

- A change Claude makes through MCP is built before Claude is answered,
  unless Claude asks for it to be built behind the window (see
  [mcp.md](mcp.md)).
- Pasting a prefab of forms builds each pasted form once as it is set
  down: 0.7 seconds for an oak three times its usual size. A prefab made
  in the game holds placed bricks, which need no fitting, and pastes
  200,000 bricks in under a fifth of a second.
- Saving, stopping a GIF recording and pressing Randomize itself are
  quick at every size measured; the times are in
  [performance.md](performance.md#progress).

## Forms

| Form | Points | Options |
|---|---|---|
| **Arch** | two feet, and a height; a conic arch has a control point between its feet instead of a height | Kind: round, pointed, triangular, elliptical, catenary, conic. A conic arch's **Weight of the middle dot** sets how hard the control pulls: under 1 rounder, 1 a parabola, over 1 nearer a triangle. |
| **Circle** | a centre, and a radius | **Facing**: which axis it faces (Z is lying flat). Stretch within its plane makes an ellipse. |
| **Spline** | any number, passed through or pulled towards | **Curve**: through its points, with **Closed loop** to join its end to its start; or a Bézier curve pulled towards them, with a weight per point for how hard it pulls, and no closed loop. Through its points, a drag that leaves a span longer than 24 microbricks along the curve adds dots on the curve along that span when you let go, evenly, so that none is longer; the curve moves by under a microbrick, and a spline has at most 64 dots. One undo takes back the drag and its new dots. |
| **Sphere** | a centre, and a radius | Solid or a hollow shell; stretch along each axis; keep the whole, a dome, or a segment between two heights. **Elongate** says what a stretch longer than round makes (see [A rotunda and a vault](#a-rotunda-and-a-vault)). |
| **Revolve** | a profile, spun about the upright through its first point | Solid, or a shell along the profile. |
| **Pyramid** | the middle of its base | Half its base, stretch along x and y, height; solid or a hollow tent. |
| **Cube** | its middle, and a dot on each of its six sides | A size along each of x, y and z, in whole microbricks; solid or hollow (see [The cube](#the-cube)). |
| **Plant** | the foot of its trunk or stem | Kind: a pine, palm, oak or beech tree; a boxwood bush, a hedge or a hydrangea; a peony, a sunflower, a tulip, petunias, daisies or daffodils, or a bed of them mixed; a single flower (a rose, a water lily or a gerbera); a Scots pine, a date palm, a birch, a willow or a cherry in blossom; a cypress or a yucca; reeds. Height, spread, three settings of its own and a seed (see [Plants](#plants)). |
| **Landscape** | three dots along its line, or the corners of its outline | A lawn: blade length, reach, how thick and how leaning the blades are, water, reeds, raised ponds, cliffs, the ground shaped with a brush, and Randomize, which makes it a landscape with plants (see [Landscape](#landscape)). |
| **Furniture** | its middle, and a dot on each of its six sides | Kind: a bookcase, cupboards, tables, seating, lights, a bed and pictures. Width, depth and height in whole microbricks; a style and a seed; and a few settings of each kind's own (see [Furniture](#furniture)). |
| **Maze** | the middle of its floor, a dot on its rim and one at the top of its walls | Kind: theta (rings) or grid (squares). Rings, ring gap, how the rings are divided, wall thickness and height, where the way in is, a floor, the way through marked, a seed; walls plain, patterned or hedge, and a hedge maze's footpath of stepping stones (see [Mazes](#mazes)). |
| **Pillar** | the middle of its foot, a dot for its radius at its foot and one at the top of its capital | Order: pier, Tuscan, Doric, Ionic, Corinthian, clustered pier or cushion. Its own height or one set, a pilaster, flutes, a base, Composite, a pedestal, an entablature, and a row of them (see [Pillars](#pillars)). |
| **Bricks** | none: its bricks are where they were put | Not in the **Form** list. Single game bricks dropped from the palette or pasted from the game, each moved, resized and turned on its own. The first brick dropped on a grid makes one (see [Placing bricks](#placing-bricks)). |
| **Imported** | its foot, and a dot at the end of its longest side | A mesh from a `.glb`, `.obj` or `.ply` file. Size, which way is up in the file, smoothed or in blocks, filled or a shell, loose pieces dropped, and its own colours (see [Meshes from files](#meshes-from-files)). |

### The cube

A cube is a box of whole bricks, so it is built with no discrepancy and
from very few bricks: one if it is solid and no longer than the longest
brick. It starts 17 microbricks each way. Drag the dot on a side to move
that side in or out by whole microbricks. The opposite side stays where it
is, so a floor already laid against a wall stays against it. The yellow dot
in the middle moves the whole cube. **Size along X / Y / Z** in the panel
sets each length about the middle instead.

Made short along one axis, a cube is a rectangular floor or wall.
A texture from the **Texture** list (see [Patterns](#patterns)) is laid through the cube's
shortest length, so it shows on the largest face: the top of a floor, or
the face of a wall. When two lengths are equally short, the pattern goes
through the height before the depth, and through the depth before the
width. A cube 6 microbricks or more through its shortest length has a
tile pattern on its four sides too. Bricks and cobblestone run on round
the cube's corners: its four sides are laid as one strip, so courses meet
at the same heights round every corner, a corner brick is one block with
its long side on one face and its end on the next (by turns, course by
course), a stone at a corner is one stone round it, and the stones of the
top and bottom rows run on over the edge onto the top and bottom. (Not with
**Courses upright**, nor on a cube too small for a brick at each end of a
side.)

Unticking **Solid** makes the cube hollow, with walls as thick as **Wall
thickness** on all six sides. A hollow cube that is too short to have room
inside between two walls is open through its shortest length instead. That
gives a frame, such as the border of a rug or the surround of a window.

### Curves as bricks

An arch, circle or spline is a curve, and is built one of three ways:

- **Flat band:** as thick as **Thickness** in the curve's plane and as deep
  as **Depth** across it. The default.
- **Round tube, Rounded:** a pipe, eight-sided in section, with its edges
  sloped. A circle built this way is a torus.
- **Round tube, Protruded:** flat bands of different widths side by side,
  smooth along the curve and stepped across it.

**Fill the area the curve encloses** fills a closed flat curve: a ring
becomes a disc, and a round-tube ring a disc with a rounded rim.

### An arch on legs

**Pillars to the ground** stands an arch on a pier under each foot. The
piers always reach the floor the view draws: raise the arch and they grow.
**Pillar height**, under the tick, is how high the arch's feet stand above
that floor, in microbricks, from 0 to the panel's **Sliders go up to**. A
new height moves the whole arch up or down, its shape, its span and its
dots unchanged with each other, and the piers fill the space below; one
step to undo. It reads the arch's height afresh after a drag of the arch,
so the two stay in step. Where the feet differ it is the lower foot's
height, and the feet keep their difference. The floor they reach is the one under
the other forms (the lowest brick of any other form, a landscape's
being the foot of its edge, less **Floor below form**), or the world's 0 where there is
no other form. An arch whose feet are at different heights leans, and so
does one on a grid tilted off level; for either the tick is greyed, with
a line saying why. A form moved under an arch on legs, or taken away,
moves the floor, and the arch's legs follow it.

An arch built as a round tube stands on its tube carried straight down to
the floor from each foot, joined to the curve with no seam. It has no
plinth, impost or column: a line says so in their place, and any asked
for over MCP or in a save are set to none with that note.

A plain pier is the arch's own band run on straight down, so the arch's
pattern runs down it with no seam. Under it:

| Setting | What it does |
|---|---|
| **Impost** | A ledge round each pier where the arch springs, a quarter of the arch's thickness tall. |
| **Plinth**, **Plinth height** | A block under each pier, wider than it on every side by a sixth of the arch's thickness, from 2 microbricks tall. It takes the arch's pattern on its sides. |
| **Column** | **None** for the plain pier, or a column of one of the [pillar](#pillars) orders, as thick as the arch is thin either way. A column needs the arch 6 thick and deep; a cushion column 8, and Ionic, Corinthian and clustered 12. An order the arch is too thin for is greyed in the list; and an arch made thinner than its column needs has its column set to the order it is built as (none, a plain pier, under 6), with a line saying why until the width or the column is changed again. It carries the arch's colour and not its pattern. With an impost, the impost is a block on the column's capital. An open arch and a window (a filled arch with Glass) stand on columns. A filled arch of brick, a wall, stands on its band carried down to the floor, and a hedge on hedge: for either a line says why in the list's place, and a column left on one (a window whose glass is taken off) is set to none with a note. |

A deep arch stands on a colonnade: under each foot a row of columns
through the depth, one at each corner, flush with the arch's faces, and
more evenly between as the depth grows, about two and a quarter
diameters of clear space apart (the classical spacing, as the Pillar's
row has). Under about two and a half diameters deep there is room for
only one column, which stands at the middle of the depth.

A window on columns has its head cut level at the springing, sitting on
the imposts or the capitals, and is glazed down to its sill between the
columns' inner faces (their widest part), stepped in round the plinths
and imposts. Its posts and rails, or its stained picture, fill that
space. Frame fills the cells between each round shaft and the opening's
straight side, so no glass meets a curved column.

Where the arch leaves its foot at a slant, a triangular or conic arch,
the band's end is squared off above the leg, so that the pier's outer
face runs straight up into the arch. An arch at an angle to the grid
stands on plain piers alone; an arch of hedge grows its hedge down its
piers, and takes no plinth, impost or column.

**Fill the area the curve encloses** on an arch on legs fills down to
the floor between them: a wall with the arch's shape cut along its top.
Glazed, it is an arched window (see [Glass](#glass)).

### A rotunda and a vault

A sphere stretched longer than round is drawn out as its **Elongate**
list says. **Stretch**, the usual, scales it into an ellipsoid, as a
sphere always was. **Vault** keeps it round, as wide as it is across its
narrower way, and puts a straight part in its middle for the rest: a dome
dragged up taller than it is wide stands on upright walls, a rotunda or a
conservatory; one stretched longer one way is a long vault with domed
ends; both at once, a tall, long greenhouse. The straight parts are whole
microbricks long, the round part's own middle section pushed straight
along, so the walls and the vault are as smooth as the dome. A sphere
round or only squashed is the same either way, and a line under the list
says what Vault makes of it. With **Glass** these are greenhouses (see
[Glass](#glass)); without, the same shapes in brick.

## Shaping a form

- **Drag a dot** to move a point or change a size. Dots snap to the grid.
- **Dots move** (in the panel) chooses the plane a dragged point moves in:
  facing the camera, or with x, y or z held still.
- **Shift + drag** a light blue size dot scales the whole form, its width,
  depth and height together by one factor, about the point it stands on
  (a cube's or a piece of furniture's middle, a plant's, maze's or
  pillar's foot, the middle between an arch's feet), so it keeps its
  proportions and stays as symmetric as it was; one step to undo. A plain
  drag of the dot still changes that one size. A landscape is not scaled
  this way (its size is the outline of its points), and says so; nor are
  placed bricks, which have the game's own sizes.
- **Ctrl + scroll** makes a circle, sphere, pyramid, cube, plant or piece
  of furniture larger or smaller. A cube keeps its proportions as nearly
  as whole microbricks allow, and so does furniture.
- **Stretch** scales a form along each axis, up to 1000 times.
- **Flip** mirrors the finished bricks along x, y or z: a dome becomes a bowl.
- **R, Numpad 7, Numpad 9**, Brickadia's own keys, turn the form within its
  grid. It is the same bricks facing another way, so a pyramid can lie on
  its side. R turns it a quarter turn clockwise seen from above; Numpad 7
  does the same and Numpad 9 turns it back, anticlockwise, about the same
  upright. Neither tips the form over. **Hold R** to choose which of the
  six directions of its grid the form's top faces: a cube shows at its
  middle, its face now outlined in blue; point the cursor at a face, and
  let go of R to turn it so (Escape lets go without turning). The face
  the cursor's ray enters by is chosen, or where it passes beside the cube,
  the side it passes, so a face turned away from the camera can be had
  too. Each turn is one step to undo. The keys do nothing while a box of
  the panel is being typed in. The browser page has R alone: it cannot
  tell the number pad's 7 and 9 from the top row's. Drag a ring for any
  other angle.
- **Neighbouring dots follow** sets how much of a dragged dot's movement the
  dots near it share, from 0 (it moves alone) to 1. The share falls away
  with distance, out to 24 microbricks. A lawn's touches never follow.
- **Snap to best fit nearby** tries each dot a whole microbrick either way
  (and half a microbrick too when **Snap dots to half microbricks** is on),
  and each size half a microbrick and a whole one either way, and keeps
  whatever fits closest, with a progress bar in the top right. **Do that after every drag** does it automatically.
- **Reset this form** puts its dots, sizes, stretch, flips and mirrors back
  to how the form starts, takes its texture off and gives it the colours
  it starts in.

### Added points

Points can no longer be added to a form to pull it out of shape. Alt +
click once did that on every form, and it was removed from all but the
lawn because it gave bad results on the sphere and on the rest. On a
lawn, Alt + click is the brush that shapes the ground (see
[Landscape](#landscape)).
A save of any other form with added points in it is refused when opened.

### Mirror

**Mirror X / Y / Z** makes the form its own mirror image along that axis,
about the middle of its points. The low side is kept and the high side
becomes its image. An arch with one foot higher than the other gets two
feet alike.

## The workspace

Several forms can be worked on together. The editor opens with one cube.

- **Click a form** in the view, or its line in the list, to edit it.
- **Drag a form by its bricks** to move it. It moves one unit at a time and
  stays the same bricks wherever it stands.
- A form dragged into another on its grid goes in, and the two are joined
  into one build by a smooth union (see [Joining forms](#joining-forms)).
  One reshaped until it reaches another is joined to it the same way. The
  forms not being moved or reshaped always stay where they are.
- **Ctrl + drag a form** to set it down on top of or beside the forms in
  its way instead, not joined to them.
- **Delete** removes the form being edited. **Ctrl+Z** and **Ctrl+Y** undo
  and redo.

### Joining forms

The form being edited goes where it is dragged, into other forms if that
is where, so a tower can be sunk into a wall or a dome set into a roof. The
moved form is then joined to the others it overlaps on its grid: the forms
become one build, with no two bricks overlapping, which the game would
refuse. A new join starts with a **Blend** of 2, a rounded seam; a form
reshaped into another is joined the same way. Moved clear of every other
form, it is let go of the join.

Where the two surfaces meet, the bricks are fitted afresh to the two forms
as one solid, so the seam has no notch in it. Away from the seam each form
keeps its own bricks. Deep inside, where blocks of one form overlap blocks
of another, the joined form's are cut back to the cells that are free.

A joined form has a **Blend** slider, from 0 to 6 microbricks.

| Blend | The seam |
|---|---|
| 0 | a sharp crease, as if the forms were carved from one piece |
| above 0 | a rounded fillet that reaches that many microbricks along each form from where they meet |

The join is fitted a microbrick at a time and then laid with stretched
ramps and corner pieces wherever one lies closer to the joined surface, so
most single wedges standing alone are gone. It is still rougher than a
sphere's own facets, because its bricks are chosen one at a time and do not
meet edge to edge as a sphere's do
([algorithm.md](algorithm.md), "Where it falls short").

A joined form stands a whole number of microbricks from the form it joins,
because the two can be fitted as one only if their bricks line up. A drag
into another form therefore moves a whole microbrick at a time, and a form joined
half a microbrick off in any other way is moved by that half, with a note
over the view. Forms built at one brick size above 1 (see
[Brick size](#brick-size)) are lined up to whole bricks of that size, and
are then joined in bricks of that size.

Two kinds of form are joined by cutting alone, with a notch a microbrick
or two deep where a sloped brick had to be left out, and the blend does
nothing to them: a form laid as a pattern, and a plant. The panel says so
under the slider.

#### Cutting a form out of another

A joined form has a tick box, **Cut out of what it joins**. Ticked, the
form is taken away from the forms it is joined to and none of its own
bricks are built: a cube through a wall is a window, and a bar through a
sphere is a hole. The form is drawn as red glass, fainter when it is not
the form being edited, so that it can still be seen, clicked and dragged.
**Blend** then rounds the rim of the hole. A form that is cut out cuts
every form on its grid that it reaches, joined or not, patterns and plants
included.

| Blend | The hole |
|---|---|
| 0 | sharp edges, as if cut with a knife |
| above 0 | a rim rounded for that many microbricks along the hole and along the form it is in |

The walls of a hole are fitted a microbrick at a time, so a round hole is
rougher inside than the same form is outside. A square one through a wall
is blocks and nothing else.

A form stays where it is when a form it sits in is reshaped. Dragging it
with **Ctrl** held sets it down on top of or beside the others, not joined.
The join, its blend and whether it is cut out are part of the form, so
undo, a save and a copy all keep them.

Ctrl can also be pressed after the drag has begun.

### Grids

The game keeps bricks on grids. The world has one, and any other grid can
stand at any angle and pass through the others. Every form in the workspace
is on a numbered grid, shown in the list.

| Button | What it does |
|---|---|
| **Add to this grid** | a new cube on the same grid, in the plain colour: set down clear of the others on it, and turned and moved with them |
| **New grid** | a new cube on a grid of its own |
| **Own grid** | moves the form being edited, and any picked with it (marked +), onto a grid of its own, where it stands: the new grid is at the old one's angle and place, so nothing moves, and from then on its rings turn these forms alone. Greyed when the form has its grid to itself. One step to undo. A grid kept level is still the world's grid in the game; it becomes a grid of its own there once it is turned. |
| **Duplicate** (or **Ctrl+D**) | a copy of the form being edited on its grid, in the same colours, set down beside it |

A new form always starts as a cube, whatever was being edited. Choose
another kind from **Form**, or drag the cube's sides to make a floor or a
wall.

An arch whose two feet differ along both X and Y stands at an angle to its
grid. It cannot be fitted smoothly there, and the panel says so. **Turn its
grid to line it up** gives the arch a grid of its own, turned so that the
arch runs straight along it, and leaves its feet where they are. The arch
is then fitted as smoothly as any other. An arch from one of the reports
this was written for went from 199 bricks to 31.

**Level feet** sets an arch's two feet at one height, the mean of their
two, each where it is across, so the span is unchanged; one step to undo.
It is greyed, saying why, when the feet are level already.

The rings stand at the middle of everything on the grid being edited. The
arrows stand at the middle of the forms they move: the form being edited and
any on its grid picked with it (Shift + click).

- **Drag an arrow** to move those forms along that axis, a unit at a time.
  They go into the forms left behind and are joined to them, unless Ctrl
  is held: then they stop short of them. On a grid at an angle they move along the grid's own axis of that
  colour, which is not quite the way the arrow points.
- With every form on the grid picked, or one form alone on it, the arrow
  moves the whole grid. A level grid moves a unit at a time; a grid at an
  angle moves freely.
- **Drag a ring** round to turn the whole grid about that axis, by any
  angle, in whole degrees.
- **Level the grid** puts a turned grid back on the world's.

A level grid is the world's own and is copied as ordinary bricks. A grid at
an angle is copied as a grid of its own, frozen in place.

### Copy and paste

| Key | What it does |
|---|---|
| **Ctrl+C** | copies the form being edited, and any others marked `+`, as a Brickadia prefab (`brickloft-build.brz`) on the clipboard |
| **Shift + click** another form | picks it as well as the one being edited (it is marked `+`), or lets it go |
| **Ctrl+A** | marks every form |
| **Ctrl+V** | adds the forms of a copied prefab back to the workspace, as forms that can still be reshaped, on the grid being worked on; a prefab from the game comes in as a Bricks form; a `.glb`, `.obj` or `.ply` file copied in a file manager is opened as a new Imported form |
| **Ctrl+D** | duplicates the form being edited, as **Duplicate** does, without using the clipboard |

The prefab carries each form's bricks, colours, place and grid, and, in its
description, the settings each form was made from. That is how a paste back
into the editor gives forms and not a fixed lump of bricks. A `.brz` made
elsewhere is pasted as a Bricks form, its bricks to be edited one by one
(see [Prefabs from the game](#prefabs-from-the-game)).

A short notice at the top of the view confirms a copy or paste and fades.
A failure shows a message that has to be closed (Enter or Escape will do).

**Very dense builds.** The game keeps a grid's bricks in chunks, cubes of
2048 units, and reads no more than 1,000,000 bricks in one chunk (its
setting `br.Msgpack.Default.MaxContainerSize`). Over that, it refuses the
whole prefab or world with "While reading field BrickTypeIndices: While
reading array length: mpack_error_too_big". So where a chunk would hold
more, the prefab or world puts the bricks over the limit on grids of their
own, frozen, at the same place and turn as the grid they came from: each
brick stands where it would have, and nothing in the game moves. A chunk
is cut into even pieces in layers from the bottom up, so each extra grid
is one block of the build. Builds under the limit, nearly all, are written
as before. (A world of 6.5 million bricks of the user's had 1.7 million in
one chunk, and the game would not open it.)

### Saving as a world

**Save as World**, beside **Copy to Clipboard**, saves the same bricks as
a Brickadia world (a `.brdb` file) in the game's worlds folder,
`%LOCALAPPDATA%\Brickadia\Saved\Worlds`, where the game lists it with your
other worlds. The world holds what a copy would: the form being edited and any marked
`+`, forms on a grid at an angle on a grid of their own, and the forms'
settings in its description, as a prefab carries them. It is not in the
browser page, which writes no files.

The name is typed in **World name** under the buttons. Left empty, it is
the name in the Saved forms box, or else Brickloft and the form's kind.
The line under it shows the file the name makes: characters Windows does
not allow in a file name (`< > : " / \ | ? *`) are left out, spaces and
dots at the ends are dropped, a name is cut at 100 characters, and a
Windows device name such as `CON` gets a `_` before it.

A world is set on the game's ground: it is lifted (or lowered) whole so
that its lowest brick rests on the ground, z = 0 in the world file, and no
brick is below it. The editor's floor is drawn under the lowest brick,
wherever that is, while the editor's 0 is where a lawn is set down. A
landscape's lowest brick is the foot of its edge, which comes down to the
bed of its deepest pond or river, far below that 0, so a landscape saved
at the editor's heights was half sunk in the game's ground. **Z offset**,
under the name, raises the world that many microbricks above the ground,
or sinks it into the ground if less than 0; 0 unless set, whole or ending
in a half (half a microbrick is the game's finest step for where a brick
stands). It is kept while the editor is open. Copy to Clipboard is not
moved: the game sets a prefab down by its own box wherever the player puts
it, so an offset would change nothing there.

A world of that name already there is never written over unasked. The
editor asks **Replace** or **Choose another name**; Escape chooses another
name, and Enter does nothing here. A world is written beside its place
under another name (`<name>.brdb.part`) and moved into place only when it
is whole, so a save that fails or is cancelled leaves the worlds folder as
it was.

A short notice says where the world was saved. If the game's worlds folder
is not there (Brickadia not installed, or on macOS or Linux, where the
editor does not know where the game keeps them), a note under the name
says so and where worlds go instead: `Documents/brickloft/worlds` in your
home folder. Move a world from there into the game's worlds folder to open
it. The environment variable `BRICKLOFT_WORLDS` names another folder to
save worlds in (see [development.md](development.md)).

### Saved forms

**Save** under **Saved forms** keeps the whole workspace: every form, with
its colours (up to 32), where it stands and the grid it is on. Saves are kept in
folders (`arches`, `domes`, or your own) under `Documents/brickloft/forms`
in your home folder, the same on Windows, macOS and Linux.

A save is a Brickadia prefab file (`.brz`), the same file Ctrl+C makes, so
the game can load it as it stands. The file holds the bricks and, in its
description, the forms they were fitted to, which is why it opens again as
forms that can still be reshaped.

**Open** puts a save in place of the whole workspace, and Ctrl+Z brings the
workspace back. **Add** adds the save's forms beside the form being edited
and on its grid, as a paste does. Dragging a save from the list onto the
view adds it too. **Go to folder** opens the chosen folder in your file
manager, where each save is a `.brz` file. **Delete** removes a save from disk after asking you to
confirm (Enter deletes, Escape cancels), since Ctrl+Z cannot bring a deleted file back. A save records the version of
its format. A `.brz` made by an earlier version (every save from before
2026-11-18) is listed but refused when opened, with a message saying so:
open it in the version that made it. The text files of one form's
settings that saves were before that (`.txt`) are not listed at all. A
save may come from anyone, so a form in it is held to what Claude may
send over MCP: at most 64 points, and for a lawn 480 touches of the brush.
One with more is refused.

## Placing bricks

Single game bricks can be placed whatever form is being edited, from the
palette across the top of the view. They are kept in a **Bricks** form,
which holds each brick where it was put. The **Form** list does not offer
it: the first brick dropped on a grid makes one, and clicking one of its
bricks edits it (the user, 2026-11-18). A prefab pasted from the game
becomes one too (see [Prefabs from the game](#prefabs-from-the-game)).

A Bricks form joins nothing by a smooth union, and nothing joins it. Two
bricks on one grid never overlap, whether they are in the same form or in
two forms, because the game refuses a brick whose box overlaps another's.
Bricks on different grids may overlap. A form dragged into a Bricks form
stops on top of it or beside it, as Ctrl stops a form against any other.

### The palette

**Bricks to place**, the bar across the top of the view, shows every
brick the editor can draw as an icon, and stays there whatever form is
edited and however far the panel is scrolled. The colour button at its
start is the colour the next brick comes in; the icons are drawn in it.
Rest the pointer on an icon for its name, unless the tooltips are off.
Drag an icon into the view to place that brick.

The icons are one row with a scroll bar under it. Drag the scroll bar, or
turn the mouse wheel over the icons, to scroll them sideways. The bar is
the same height however wide the window is and however many icons it
shows (the user, 2026-11-18).

The search box after the colour button keeps only the bricks whose name
holds what is typed, in any case: every word typed must be in the name
the palette gives the brick or in its game asset name. "round", "pole",
"oct" and "B_2x2" each find what they say. Empty the box, or press Escape
in it, to show every brick again. The box stays where it is while the
icons scroll.

Carried over the view, the brick itself is drawn where it would land, in
its colour and the view's light, inside a pale glass a hair larger than
it, and it moves with the pointer half a microbrick at a time; its icon is not
drawn there (the user, 2026-11-18). Where there is no room for it, it is
drawn as red glass alone. Let go, it is placed exactly where it was
shown. Over the panel and the bar, where it cannot land, the icon follows
the pointer instead. Escape, or letting go over the panel or the bar,
puts it back and places nothing.

- It lands against the face of the brick or form under the pointer, or on
  the floor if there is nothing there. Across that face its middle goes
  to the half microbrick nearest the pointer, so it can stand centred on
  a brick of either width: a 1x1 round brick centred on a 2x2 plate, or a
  microbrick one wide on one two wide. Where the pointer is within a
  microbrick of a place that lines the brick up with the brick under it,
  it goes there instead: centred on that brick, or flush with one of its
  sides. It lands under the pointer on a screen scaled above 100% too.
- If that spot is taken, it goes to the nearest free place out from the
  face, then up, then to the sides.
- It goes into the form being edited if that is a Bricks form on the grid
  it lands on. Otherwise it goes into a Bricks form already on that grid,
  or a new Bricks form is made there. Bricks dropped side by side are
  therefore one form, and the workspace list does not grow by a form for
  each brick.
- It is placed at its game size if it is a basic brick, and at a small
  size that shows its shape if it can be resized: 2 microbricks each way
  for a microbrick shape, 2 across and 6 long for a pole, 2 stud widths
  (10 microbricks) across for a plate.
- It comes in the bar's colour, plain at first, and it is the brick
  picked afterwards, in the Bricks form it went into, which is then the
  form being edited.

| Bricks | Sizes |
|---|---|
| The nine microbrick shapes | any size from 1 to 4000 along each of their three axes, a wedge's slope included |
| Pole | any length, and any size across each way, so a pole may be oval |
| Rounded half and rounded corner microbricks | any size; the half is at least 2 across its flat side |
| Round, octagonal and converter bricks | one size each (see [Poles, round and octagonal bricks](#poles-round-and-octagonal-bricks)) |
| Square plate, round plate, thin lattice | across both ways, a stud (5 microbricks) at a time; never in thickness |
| Tile and smooth tile | a stud across and a plate (2 microbricks) up at a time |
| Studded plate and brick (`PB_DefaultBrick`) | a stud (5 microbricks) across and a plate (2 microbricks) up at a time, from a 1x1 plate; the bar offers a 1x1 plate and a 1x1 brick, three plates tall |
| Ramp (`PB_DefaultRamp`) | from 2 studs long, 1 wide and a plate tall, by studs and plates |
| Ramp inner corner (`PB_DefaultRampInnerCorner`) | from 2 studs each way and a plate tall, by studs and plates |
| Box-shaped basic bricks: a 1x1 or 1x4 brick with studs on its side, a 1x2 or 2x2 plate with one stud | one size each, drawn as plain boxes |

The studded plate, the ramp and the ramp's inner corner keep to the stud
grid, as the game places them (the user, 2026-11-20): dropped from the
bar, a studded brick's corner lands a whole number of studs from the
world's origin across the face it lands on, and dragged or moved by its
arrows it goes a stud across or a plate up at a time. Its dots resize it
by studs and plates. The game's studded cube is not offered, and a paste
lists it with the bricks it leaves out.

### Picking and changing bricks

Click a brick of a Bricks form to pick it, and Shift + click to add bricks
to those picked or let one go. The picked bricks are outlined in light
blue. Clicking a brick of another Bricks form edits that form and picks
the brick. Picking by dragging a rectangle is not offered yet.

While a Bricks form is edited, the panel shows **Placed bricks** where the
**Form** list is, and the Bricks section under it in place of the size,
texture and colour settings. The list is left out because choosing a form
there would make the Bricks form that form and drop its bricks: another
form is edited by clicking it, or added with **Add to this grid**.

Picked bricks are moved and resized with no mode to choose: where the
press lands decides (the user, 2026-11-18).

- **A dot:** a brick picked alone has a light blue dot on each side the
  game lets it be resized along, and none at all if it is a basic brick
  of one size. Drag a dot to move that side, in the steps the game
  resizes the brick by; the side opposite stays. A brick in the way stops
  the side short of it. Each resize starts from the brick's size as it
  is, so a resize along y keeps one made along x. With several bricks
  picked there are no dots, since a dot would resize one of them alone.
  On a small brick the dots are smaller, their radius an eighth of the
  shorter side of the face they sit on, so that a press in the middle of
  a 2 by 2 by 2 microbrick drags it and does not take hold of a dot,
  unless the brick is seen nearly face on. They stay at least a few
  pixels across.
- **An arrow:** the red, green and blue arrows stand at the picked
  bricks, and dragging one moves them all along its axis half a
  microbrick at a time, stopping short of a brick in the way. With none
  picked, the arrows move the form's grid, as they do for any form.
- **The brick itself:** dragging a picked brick moves every picked brick
  half a microbrick at a time, in the plane facing the camera. A brick in the
  way stops them: they come to rest on top of it or beside it. With
  **Ctrl** held they keep their height: they move on the level through
  the point held, and a brick in the way stops them short of it. Ctrl can
  be pressed or let go during the drag. (For a form, Ctrl + drag sets it
  down on top of or beside other forms instead of joining them; placed
  bricks never join, so for them Ctrl keeps the level.)
- **Anywhere else:** the view's usual mouse actions.

A placed brick stands anywhere in half microbricks, the game's own unit
for where a brick stands, and its size is in whole microbricks, in the
steps the game resizes its asset by. They stood on whole microbricks, so
a brick could not be centred on one of the other parity, such as one
microbrick wide on two (the user, 2026-11-18). Forms fitted with bricks,
and their joins, are still built on whole microbricks.

**Bricks move** in the section keeps a drag of the brick itself to a
plane, as **Dots move** does for a form's dots. The section also shows
how many bricks the form has and how many are picked, names the brick
picked last and its size, and has the picked
bricks' **Colour** and **Material** (plastic, metallic, glow, translucent,
hologram; a colour with alpha under 255 is the game's glass, as everywhere
in the editor). **Turn picked** turns them a quarter turn about X, Y or Z,
together, about the middle of the box round them. **Delete picked** and
**Duplicate picked** do what Delete and Ctrl+D do.

| Key | What it does in a Bricks form |
|---|---|
| Ctrl, during a drag of a picked brick | keep the picked bricks at their height |
| X, Y, Z | turn the picked bricks a quarter turn about that axis; with Shift, the other way |
| R, Numpad 7, Numpad 9; hold R | turn the picked bricks about the upright, or stand them with the first one's top to a face, as for a form |
| Delete, Ctrl+X | delete the picked bricks; with none picked, the form |
| Ctrl+D | duplicate the picked bricks beside them; with none picked, the form |
| Ctrl+C | copy the picked bricks alone; with none picked, the form and any marked `+` |

A turn into another brick on the grid is refused, with a note over the
view. Each placement, move, resize, turn and deletion is one step to undo.
R and the number pad's 7 and 9 turn the picked bricks, or all of the
form's bricks if none is picked (see
[Shaping a form](#shaping-a-form)); held, R stands them with the first
picked brick's top towards the face chosen.

A Bricks form is saved and copied with its bricks: each brick's asset,
turn, place in half microbricks, size, colour, and its material where
that is not plastic.
Ctrl+V of a copied Bricks form gives it back as it was.

### Prefabs from the game

A prefab copied in the game, or any `.brz` file not made by this editor,
is pasted with Ctrl+V or dropped on the window as Bricks forms, a form to
each grid it has bricks on, set down beside what is there:

- Every brick the editor can draw comes in as it is, in its colour. Glass
  comes in as a colour with alpha (its intensity read as that alpha), and
  metal, glow and the rest keep their material and intensity. What each
  brick stops, and whether it is seen, are kept too.
- Every brick keeps its place exactly, to the half microbrick, in the one
  form, including bricks that stand half a microbrick off the others. Such
  bricks each went into a Bricks form of their own until placed bricks
  could stand on half microbricks: the user's Smaller Sunflowers pasted as
  eight forms, and pastes as one.
- Copied back with Ctrl+C, the prefab is the same bricks as the one
  pasted, moved as a whole, less what was left out. Each of the user's
  example prefabs was pasted and copied back this way and compared brick
  by brick.
- Bricks the editor cannot draw are left out, and one message names them
  with how many of each. Their names are shown in the panel, under the
  **Form** list, as **Left out of the last paste**, and every name ever left out is added to
  `missing-bricks.txt` beside the settings file (see [The window](#the-window)),
  in `%LOCALAPPDATA%\brickloft` on Windows or `~/.config/brickloft` on
  macOS and Linux: one name to a line, sorted. If the file cannot be read
  or written, the paste still happens and the message says so.
- **Several grids.** A prefab may hold bricks on the world's grid and on
  grids of their own: a frozen grid set down beside a build, a vehicle's
  grid, the parts of a build at an angle. Each grid comes in as a Bricks
  form on a grid at the same turn and place, and all of them are one
  **group**, shown in the workspace list as `group N`. The group is set
  down as a whole, and dragging any of its forms by its bricks or by an
  arrow moves the rest by as far, so the parts stay exactly where they were
  relative to each other. It moves by whole half microbricks of the
  world: a form on a grid at an angle dragged within its grid takes its
  grid with it to the nearest such step instead. The rings turn the grid
  of the form being edited alone. A paste is one step to undo, and a move
  of the group another. Each paste is a group of its own; a form copied
  with Duplicate is in none. Grids that stand at the same place and turn,
  as the pieces of a very dense build cut onto extra grids do (see
  [Copy and paste](#copy-and-paste)), come in as one form, unless a brick
  of one overlaps a brick of another, which keeps them apart as the game
  had them. A level grid standing apart from the world's stays a grid of
  its own (shown as `level, apart`): its bricks put on the world's grid
  could overlap the world's own. Copied back, each grid is written at its
  turn exactly and its place as the file keeps one (single precision), its
  bricks as they were. A grid that moved in the game (not frozen) is
  copied back frozen, as every grid the editor writes is.
- Lights and other components on a brick are not kept, and the bricks
  inside a microchip (the chip's logic, on a grid of its own that stands
  nowhere in the build) are not read; the message counts both.

## Patterns

**Texture**, the tinted box under the settings every form shares, lays a
cube or any curve as a pattern in
place of plain brick. The list starts at **none**, and a form has one
pattern at most. A cube made short one way gives a rectangular floor or
wall, a filled circle a round one, and a curved band a path. How each
pattern is made, and why that way, is in [algorithm.md](algorithm.md),
sections 7.8 and 7.9. A sphere, an arch, a cube and a circle can also be
glazed: see [Glass](#glass). A cube, an arch, a circle and a spline can
have a picture laid on their flat faces: see [Canvas](#canvas).

| Texture | What it lays |
|---|---|
| **stepping stones** | separate stones of any shape with gaps between them. With **Gap** at 0 the stones are fitted together, as in a paved floor. |
| **medallions** | a few ringed figures repeated over the whole floor |
| **rug** | a Persian carpet: nested borders, a lobed medallion with pendants, corner pieces, and scrolling stems with flowers and leaves |
| **planks** | a floor of boards |
| **bricks** | courses of bricks, every one a rectangle, with or without mortar, and bevelled on every flat face if you like |
| **cobblestone** | stones of any shape fitted together, with or without mortar |

<img src="images/stepping-stones.png" width="340" alt="A curved path laid as stepping stones"> <img src="images/pattern-stones-fitted.png" width="340" alt="A square floor of stepping stones fitted together with the gap at 0">

<img src="images/pattern-medallions.png" width="340" alt="A floor of medallions: ringed squares, lozenges and octagons repeated in rows"> <img src="images/pattern-planks.png" width="340" alt="A floor of boards of many lengths laid in rows">

<img src="images/pattern-rug.png" width="690" alt="A rug 240 microbricks by 160: borders with a swinging stem and flowers, a lobed medallion at the middle with a pendant at each end, corner pieces, and coiling stems with flowers over the field">

<img src="images/pattern-bricks.png" width="225" alt="A floor of bricks all alike in a half-brick bond with mortar between, seen from above"> <img src="images/pattern-bricks-bevelled.png" width="225" alt="The same floor at an angle with Bevelled ticked: the top of every brick slopes down to the mortar on all four sides"> <img src="images/pattern-cobblestone.png" width="225" alt="A floor of cobblestone seen from above: grey stones of many shapes fitted together with dark mortar between">

### Where a pattern is laid

Stepping stones need a flat form: a floor or wall made from a cube, a
flat band or a filled outline. They follow the curve, so a spline drawn across the ground
becomes a winding stone path as wide as the band's **Thickness**. Stones
fitted together with the gap at 0 share their edges: the two stones either
side of an edge are laid to the same straight line, with sharp corners
where three meet. Slivers can remain at the rim of the floor and along an
edge that is nearly level.

On a **Cube** the stones go round all six faces. Each face's stones are a
fifth of a stone deep, and one microbrick at the least, over a core in
the pattern's first colour, which shows in the gaps. A stone that reaches
an edge carries on round it as the same stone in the same colour: each
place on the box belongs to the stone whose middle is nearest to it
through the air, and a place on an edge is equally far from that middle
seen from either face. A box with no room for stones on two opposite
faces and a core between them (twice the stones' depth and one more)
has its stones pushed through it, as a floor's are. A hollow box closed
all round is laid the same way where its walls are thicker than the
stones are deep.

The other five patterns are made of tiles one microbrick across. A tile is
one colour, or it is cut along a diagonal into two triangles of two
colours. A tile pattern colours a form and never reshapes it. The form is
fitted exactly as it would be with no pattern, and its bricks then take
the pattern's colours. The sloped bricks along the form's edge stay where
they are, and each takes the pattern's colour at its middle.

| The form | Where the tiles go |
|---|---|
| flat: a cube, a flat band, a filled outline | through the form, so the pattern shows on both of its faces |
| flat in part: a disc with a rounded rim, a round tube broad enough to have a flat top | on the flat part. The rest keeps its bricks, in the pattern's first colour. |
| a box, solid or hollow and closed all round, 3 microbricks or more each way | on all six faces, one microbrick deep, each face with the pattern over its whole area, over a core in the pattern's first colour |
| another form with flat sides, 6 microbricks or more through | on its sides as well, one microbrick deep |

<img src="images/pattern-box-sides.png" width="340" alt="A box 60 microbricks by 44 and 24 tall laid as bricks: bevelled bricks on its top, and the same bricks flat on its sides"> <img src="images/pattern-rounded-disc.png" width="340" alt="A disc with a rounded rim laid as medallions: the pattern covers its flat top, and the sloped bricks of the rim are plain">

A side takes the pattern only where it is a flat face. The rim of a disc
is a curve built of short flat steps, so it stays plain.

Bricks are laid in courses on flat faces, so they are not offered for a
**Sphere**, a **Pyramid**, a **Revolve**, an **Imported** model or a band
with **Round tube** ticked. A form of those that comes by bricks (from
the form it was changed from, from MCP or from a save) is built without
them: **Texture** is set to none, and a note says why and what to set.
These are curved two ways at once, like a dome, and straight bricks
cannot follow them. A band curved one way, along its line, is a curved
wall, and takes them (see [Curved walls](#curved-walls)).

### Curved walls

A band in **bricks** or **cobblestone** that stands as a wall is built of
straight pieces only, as a builder lays a curved wall: an **Arch**'s band,
a **Circle**'s ring, an **Arc**, or a **Spline**, lying on the ground and
at least as tall (its depth) as it is thick, or standing upright and at
least as thick as one brick or stone is long (8 microbricks for bricks of
Size 2, 7 for cobblestone). Lower than that, a band on the ground is a
path, and its top is paved as a floor; thinner than that, an upright
band such as an arch keeps its fit on its own grid, its front showing the
pattern in courses, where segments would be flat slabs.
The same goes for a theta maze's walls (see [Mazes](#mazes)).

The wall is cut along its line into straight segments, each on a grid of
its own turned to the wall there, and laid in cubes, with no ramp on the
curve:

- **Lengths follow the curve.** A segment runs as far as its chord stays
  within half a microbrick of the curve, so it is long where the wall is
  nearly straight and short where it bends tightly, then is cut back to
  whole bricks (or stones) where it is a brick or more long. On a circle
  every segment is the same length but the last two, which share what is
  left.
- **Corners meet.** The rows of each segment end on the line that halves
  the turn between it and the next. Bricks are whole microbricks, and two
  grids at an angle cannot share an edge, so one segment's rows reach that
  line and the next segment's start at the first microbrick clear of them:
  no microbrick is laid twice (two in one place flicker in stripes), and
  the wedge left at a joint is under a microbrick. On the outside of a
  bend each row's last brick or joint is drawn out to reach the line.
- **Courses run on.** The pattern is drawn once along the whole wall and
  every segment reads it where it lies, so the courses are at the same
  heights all round and the staggers hold across every joint.
- **Whole pieces.** A brick or stone that a joint falls through is laid
  whole on the side that holds most of it, as long as it then leaves the
  next segment's face by half a microbrick or less; past that it is cut
  at the joint. Cobblestones are always whole; a long brick at a tight
  bend may be cut.

Each segment is a grid of its own in a copied prefab or a saved world,
frozen at its turn, and all move with the form. An arch on legs keeps
its sloped fit, since its band runs on into its piers.

Medallions and the rug are their own mirror images and are set out from
the middle of the floor.

A tile is one brick, so a pattern's detail is its brick count: a rug 240
by 160 is some twenty thousand bricks. Make the form larger for more
detail.

A rug wants a large floor. Its parts are drawn afresh for the size it is
given, and it shows all of them from about 100 microbricks across. The
picture above is 240 by 160. Under 48 microbricks on its shorter side it is
set out as a small rug: single lines for guards, a border of whole
lozenges with a star in each corner, the corners of the field cut off on
the diagonal, and a medallion of one or two layers. Nothing on it is cut
short.

<img src="images/pattern-rug-small.png" width="340" alt="A rug 48 microbricks by 36 seen from above, with a border of whole lozenges, a star in each corner, and a small medallion">

### The settings of a pattern

Each pattern shows the settings it has a use for.

| Setting | Patterns | What it does |
|---|---|---|
| **Stone size** | stepping stones | about how far apart the middles of neighbouring stones are, from 3 microbricks. A stone is a little under this across. |
| **Gap** | stepping stones | how wide the space between stones is, 0 to 8 microbricks. 0 fits them together. |
| **Uneven** | stepping stones | 0 for stones as alike as scattered stones can be, 1 for small ones crowded among large |
| **Size** | planks, bricks, cobblestone | how large the boards, bricks or cobbles are, 1 to 8. 2 is the usual size, 1 half of it and 4 twice. |
| **Uneven along** | cobblestone | how unlike one another the cobbles are along the rows, 0 to 100%: it moves each stone from side to side |
| **Uneven across** | cobblestone | the same across the rows: it moves each stone up and down |
| **Mortar between** | bricks, cobblestone | a microbrick of mortar between one piece and the next. Without it the pieces touch and are told apart by their shades alone, so give the pattern several colours. |
| **Tops** | bricks | **Flat**; **Bevelled**, which slopes the top microbrick of every brick down to its edge, all round it; or **Mortar sunk**, which leaves the bricks flat and lays the mortar one microbrick below them (with mortar only) |
| **Grooved** | planks of **Size** 3 or more | slopes the last microbrick of every row of boards down to the next row, so each row stands one microbrick proud of the one beside it |
| **Mortar sunk** | cobblestone with mortar | lays the mortar one microbrick below the stones |
| **Horizontal Stagger** | bricks | bricks of many lengths, laid so that no brick's top or bottom edge starts and ends where the brick over or under it does, and no upright joint lines up with one in the course above or below |
| **Vertical Stagger** | bricks | bricks of three heights about a course's, laid so that no brick's left and right sides start and end where those of the brick beside it do, so no line between courses runs on |
| **Courses upright** | bricks | runs the courses up the floor instead of across it, so the bricks stand on end |
| **Border** | medallions, rug | how many microbricks of plain ground are left round the edge, 0 to 6 |
| **Seed** | all | which one of the pattern: each whole number is a different one. **Another** takes the next number and the next of the pattern's sets of colours. |

Bricks start with **Horizontal Stagger** ticked and **Vertical Stagger**
unticked: level courses of bricks of many lengths. With both ticked, both
rules hold at once. With both unticked, the bricks are all one length in
the usual half-brick bond, each course moved half a brick along from the
one before. (How far it is moved is the `stagger` setting, which MCP and
a save can set and the panel does not show.) Cobblestone starts at 60%
both ways, because cobbles all alike are a grid of squares.

**Bevelled** is real depth. The top microbrick of each brick is built of
a sloped brick along each side and a hipped one at each corner, with the
mortar at the foot of the slope. The sloped pieces along a side are joined
into one long brick, so the top of a brick is nine bricks: four slopes,
four corners and a block between them. The bevel needs a form 2 microbricks or more deep and does nothing to a
shallower one. It is cut into every flat face: all six faces of a box,
the top of a floor and its underside where the floor is 3 microbricks or
more deep, and the flat sides of other forms. Cobblestone has no bevel, because a
cobble's sides run at any angle and no brick slopes along them cleanly.

**Grooved** and **Mortar sunk** are the depth planks, cobblestone and
bricks have past a bevel. A brick is bevelled or its mortar sunk, not
both, since both cut the same top microbrick.
Both are off to begin with, one microbrick deep, and cut into the top of a
form 2 microbricks or more deep. Grooved planks are whole microbricks and
one long ramp to each board. The setting is offered from **Size** 3,
because a narrower board would be half ramp and the floor would look
ribbed. Sunk mortar is whole microbricks only: the stones or bricks keep
their top microbrick, flat with upright sides, and the mortar does not.

Unlike grooves, sunk mortar and a bevel go round every face. A
**Cube**, solid or hollow and closed all round, is built as a core of
mortar one microbrick in from every face, a handful of large bricks,
under a shell one microbrick deep. With the mortar sunk the shell is the
bricks or stones alone; bevelled, it is the bricks' bevelled tops alone.
Where the pattern has mortar the shell has a gap and the core shows
through, so the mortar is one microbrick down on all six faces and on
every edge and corner. The faces start their courses at the same corner,
so a course meets itself round an edge. (A hollow box with walls one
microbrick thick has no room for a core, and keeps its faces as they
were laid.) Another form with flat sides has its mortar sunk, or its
bricks bevelled, on its top, its underside (where it is 3 or more deep)
and its sides.

<img src="images/pattern-planks-grooved.png" width="300" alt="A floor of grooved planks, each row of boards one microbrick proud of the next"> <img src="images/pattern-cobblestone-sunk.png" width="300" alt="A floor of cobblestones standing one microbrick proud of sunk mortar"> <img src="images/pattern-bricks-sunk.png" width="300" alt="A floor of flat bricks in a running bond, each standing one microbrick proud of sunk mortar">

### The colours of a pattern

Choosing a pattern sets the form's colouring to **As the pattern has it**
and brings in colours the pattern starts with: a rug's reds and blues, a
floor of planks' browns. Colours you have set yourself for a pattern are
kept when you change to another pattern. **Another** always moves to the
pattern's next set of colours.

A pattern numbers its parts, and the colours are shared among the parts.
The first colour is the ground, or the mortar of bricks and cobblestone,
and it is used for nothing else. The other colours go to the pattern's parts in turn.
With two colours the whole pattern is one colour on the other. Each colour
you add with **+** picks one more part out, up to eight colours.

<img src="images/pattern-medallions-two-colours.png" width="300" alt="A floor of medallions with two colours chosen, the whole pattern in one colour on the other"> <img src="images/pattern-medallions-five-colours.png" width="300" alt="The same floor with five colours chosen, each of its four figures in a colour of its own">

The rug needs all eight of its colours. Its numbers are tones (lines, a
dark ground, a pale ground, petals, leaves, shade, hearts) that come back
in every part, so with two or three colours its border and medallion turn
into solid blocks.

Planks and stepping stones have no ground. Each board or stone takes one of
the colours, and the sets they start with are shades of one wood or one
stone.

An **arch** can be built as clipped hedge: choose **hedge** in its
**Texture** list. Its band is then the Plant form's hedge, with tufts of
leaves over every face, inside the opening as well as outside, light on
top and dark underneath, on stems at its two feet. **Density**,
**Looseness**, **Berries** and a seed appear under the list, and it comes
in the hedge's sets of colours. The opening keeps the plain arch's shape:
the leaves stand into it by one microbrick at the most. A hedge is at
least 6 microbricks thick, so a thinner or shallower arch is built 6 by
6, and the panel says so. **Filled** has no effect on an arch of hedge.
An arch 60 across is about 5,000 bricks.

<img src="images/arch-hedge.png" width="330" alt="A round arch built as clipped hedge on stems"> <img src="images/arch-hedge-pointed.png" width="330" alt="A pointed arch of hedge with red berries">

### Glass

A sphere, an arch, a cube, a circle and a spline offer **glass** in their **Texture**
list: panes of the game's Glass material held in a frame, laid out as
that kind of building is glazed. A sphere's list holds nothing else. How
the frame and the panes are laid out is in [algorithm.md](algorithm.md),
section 7.14.

| The form | What glass makes of it |
|---|---|
| a sphere, a dome or a segment | a geodesic dome, its windows of 3, 5, 6 or 8 corners: triangles, pentagons, hexagons with twelve pentagons among them (the usual), or octagons with a small square where four meet. A dome or a segment has a rail round its flat rim. |
| an arch | a greenhouse: ribs that follow the arch's curve, one at each end and more between, and purlins along its depth, one at each foot and more between |
| a cube | a hollow glass box, whether **Solid** is ticked or not. Each of its six faces is a window grid of its own, with a frame round its edge, bars across it and panes set into the wall, and the inside is empty. **Solid floor** makes the bottom face frame to stand on. A box too thin to hold two walls with a gap between them is one window through its shortest length. |
| a sphere vaulted | a glass rotunda or vault: the dome's windows on its round part; its upright walls barred as a greenhouse's walls are, posts evenly round (a multiple of four, so one stands at each side), rails up them the panes' height apart, and a rail round the foot and where the dome begins; a long vault's barrel ribbed across, the panes' width apart, with purlins along it evenly round its arch. **Pane height** is shown for a vaulted sphere for its rails and purlins. |
| a circle lying flat deeper than 3 | a round greenhouse, once a filled circle with Glass facing Z is more than 1.5 times as deep as a circle starts (2): upright glass walls round the circle, its **Depth** tall, its wall the **Thickness** centred on the circle's line, posts evenly round and rails up them, standing open on a rail on the ground; under a **Roof**: **Dome** (the usual), the glass rotunda's dome as tall as the radius; **Cone**, as tall, its posts carried up to the top as rafters with rings round it; or **Flat**, a lid within the walls' height, rafters and rings again. At 3 or less it is the round window, and so is a circle facing X or Y at any depth: standing up, it is a window in a wall. Thickness 4 or more stands the frame proud of the panes. |
| a circle | a round window: a rim, a boss at the middle, rings between, and spokes from the boss outwards, after a round window the user built. A ring takes no glass: Glass on an unfilled circle ticks **Fill**, and unticking Fill on a glazed circle ticks it again, each with a line saying why (take the glass off first for a ring). |
| a spline lying flat in one plane | its band a greenhouse along the spline, as an arch's is, or a curved glass wall where it stands upright; filled, a window of its outline: a rim, with posts and rails across the opening, at least 3 deep with its pane at the middle. A spline whose points do not lie in one plane, or a round tube, cannot be glazed: its glass is taken off, its Texture set to none, and the panel says why. |
| an arch on legs | a greenhouse with upright walls: the piers are the arch's band run on down, glazed as it is, so the purlins run on down them as the walls' rails, with a sill of frame on the ground, and the ribs become the walls' posts. On columns, the columns, plinths and imposts are frame, and only the roof is glass: a column cannot hold a pane. |
| a filled arch | an arched window, at least 3 deep with its pane set into the middle: the arch's band is its frame, a sill runs along the bottom, posts and rails bar the opening below the springing, and the head is barred as a cathedral window's where it is at least two fifths as tall as the window is wide (the posts run on up, and a band of tracery follows the arch), or as a round window's where it is flatter (spokes and rings about the middle of the springing line). On legs, the window reaches the floor. Which head gets which is a proposal awaiting the user. |

<img src="images/glass-dome.png" width="340" alt="A dome of radius 30 glazed with hexagons and pentagons in a dark grey frame, with a rail round its rim"> <img src="images/glass-dome-octagons.png" width="340" alt="The same dome glazed with octagons, with small square panes where four octagons meet">

<img src="images/glass-greenhouse.png" width="340" alt="A round arch 60 microbricks across and 120 deep glazed as a greenhouse, with ribs along its curve and purlins along its depth"> <img src="images/glass-room.png" width="340" alt="A glass room 160 microbricks long, 48 wide and 40 tall, its walls and roof window grids in a dark grey frame">

<img src="images/glass-round-window.png" width="340" alt="A round window of radius 20: a rim, a boss, and eight spokes with glass between them"> <img src="images/glass-corners-3.png" width="340" alt="A dome of radius 30 asked for 3 corners: triangles">

<img src="images/glass-corners-5.png" width="340" alt="A dome of radius 30 asked for 5 corners: the dodecahedron's pentagons">

The frame is the form's whole wall, at its **Thickness** (a circle's at
its **Depth**), and each pane is a thinner sheet at the middle of the
wall, so the frame stands proud of the glass on both faces. A pane is 2
microbricks thick on a sphere or an arch and 1 or 2 on a box or a circle,
whichever puts it at the middle. Choosing glass raises the Thickness to 4
on a sphere or an arch and to 3 on a box, and a circle's Depth to 3: the
least that lets the frame stand proud. A round window, a box glazed as
one window and each wall of a glass box are built at least 3 deep
whatever their size says, so that the pane is set into the frame on both
faces: a round window's Depth slider starts at 3, and the panel says so
when a saved window, a thin box or a glass box's Thickness asks for less.
A box 1 or 2 through grows a microbrick on each face. A solid sphere is
glazed as a shell of its Thickness as well.

A box is a glass box when every side is longer than twice its wall, so
that two walls fit back to back with a gap between them: with walls of 3,
every side 7 or more. Otherwise it is one window through its shortest
length, such as a pane 20 by 1 by 16. A glazed box is hollow either way,
so the **Solid** tick is greyed while the box has glass, with a line
saying why, and the **Wall thickness** slider is shown. Each face counts
its own bars across the opening inside its edges, so all its panes are
alike, and two faces that share an edge have their bars meet there.

Each microbrick is frame or glass by where its middle lies, so the side
of a bar that runs at an angle to the grid is a step of whole microbricks
on every form. A glazed sphere or dome is whole microbricks alone, with
no ramps or wedges: each is kept where its middle lies inside the frame
or the pane. Deciding by the middle keeps a dome the mirror image of
itself across the planes it shares with the grid. A greenhouse's curved
roof and a round window's outline keep their ramps and wedges, as the
plain forms have them. The same sphere without glass is built as before,
with ramps and wedges on its curves.

The bars are of two kinds. Posts are the upright ones, so a pane's width
is the space between two posts. Rails are the ones across, so its height
is the space between two rails.

| Setting | What it does |
|---|---|
| **Pane width** | about how wide each pane is between two posts, 6 to 64 microbricks: along a box's length and breadth, an arch's depth, across a dome's panes, and round a circle's rings. The panes are made alike and as near this as a whole number of them allows. |
| **Pane height** | about how tall each pane is between two rails, 6 to 64: up a box's walls, along an arch's curve, and from one ring of a circle to the next. A dome has none: its panes are as tall as they are wide. |
| **Post width** | how wide each upright bar is, 1 to 4 microbricks: a box's posts, an arch's ribs, a dome's bars, a circle's spokes |
| **Rail width** | how wide each bar across is, 1 to 4: a box's rails, an arch's purlins, a dome's rim, a circle's rings and rim |
| **Corners per window** | the most corners a dome's windows have: 3 (triangles), 5 (pentagons), 6 (hexagons with twelve pentagons) or 8 (octagons with squares). The slider steps through these four alone. A smaller dome has fewer, and the panel says how many are used. |
>>>
@@@ docs/features.md
<<<
a second. A filled arch, an arch or a circle built as a round tube, and a
cube with points added to it are built plain.
===
a second. An arch or a circle built as a round tube, and a cube with
points added to it are built plain. The frame is blocks of the form's own
microbricks. Poles, on grids of their own at the bars' angles, are
designed and not built yet, so there is no Frame list; a save or MCP
asking for poles is set to blocks, with a note saying why.

Choosing Glass, or Hedge, moves Thickness and Depth up to what the
texture needs (and Glass ticks a ring's Fill). Choosing another texture,
or none, puts each back as it was, unless you changed it since. Every
texture comes in its own colours, alpha and all; leaving Glass for none
keeps colours of your own but makes them solid.
| **Solid floor** | on a glass box, makes the bottom face solid frame to stand on, as a greenhouse stands on solid ground. Unticked, the usual, all six faces are glass. A box glazed as one window has no floor, and the tick is greyed. |

A bar that runs at an angle to the grid (a dome's bars, an arch's
purlins, a circle's rings and spokes) is at least 2 microbricks wide,
because a bar one microbrick wide there breaks into cells that touch only
at their corners; the panel says so when a slider is below that. A
circle's spokes along the axes of its face are a whole number of cells
wide. About a cell's middle, which is where a circle's point usually is,
that is an odd width, so a width of 2 asked there is built 3.

Glass comes in its own sets of colours: the first colour is the frame
and the second the glass. How see-through the panes are is the glass's
**Transparency**, 0 to 10, the game's own steps of glass: 0 is glass
that is not seen through, 10 wholly clear, and 5, the usual, half way.
It sets every pane of the window, plain or stained, over the alpha of
each colour (see [Transparency](#transparency)); the frame and the lead
stay solid. The panes had been eight tenths clear, which the user found
too clear in the game (2026-11-23). The panes are the game's Glass
material whatever their Transparency. The editor draws the panes seen
through, more faintly the clearer they are. A change of Transparency
builds nothing: the bricks are the same, only coloured otherwise. Glass is laid at single microbricks only, because
a bar one or two microbricks wide has no coarser form; a glazed form over
**Most cells in one form** is refused, not built in larger bricks. A dome of radius 30 is about 2,600
bricks and one of radius 60 about 10,700, each built in under a tenth of
a second. A filled arch, an arch or a circle built as a round tube, and a
cube with points added to it are built plain.

A dome's windows step down to fewer corners as it gets smaller, from 8
to 6, 5 and 3, never more than asked, wherever its smallest window would
be under 6 microbricks across between its bars at the fewest windows its
tiling can have. With posts of 2, octagons need a radius of 21.3,
hexagons 14.5 and pentagons 7.2; smaller domes are triangles, a
tetrahedron's four at the smallest, and always have a frame.

<img src="images/glass-step-down-r15.png" width="225" alt="A dome of radius 15 asked for 8 corners, built with hexagons"> <img src="images/glass-step-down-r10.png" width="225" alt="A dome of radius 10 asked for 8 corners, built with pentagons"> <img src="images/glass-step-down-r5.png" width="225" alt="A dome of radius 5 asked for 8 corners, built with triangles">

#### Stained glass

Glass has a **Kind**: **Plain**, everything above, or **Stained Glass**,
pieces of glass of many colours with lead round each piece, as real
stained glass is leaded. Every form that takes glass takes both kinds,
and a stained form keeps the plain form's frame and outline cell for
cell: its colours are chosen after its shape is fitted, so they never
change it. Stained glass comes in its own sets of colours, the lead first
and then eight glasses (a blue, a red, a green, a gold, a pale glass, a
violet, a deep blue and a leaf green). How clear the glass is, the
Transparency, is set as for plain glass, and its usual 5 leaves the
colours strong enough to read with light behind them. Changing the Kind brings that kind's colours, unless
the colours are your own. How stained glass is laid is in
[algorithm.md](algorithm.md), section 7.14, Stained glass.

| The form | Stained glass |
|---|---|
| a round window (a filled circle), an arched window (a filled arch), a spline's filled outline, a box's face | a **picture** where the face is at least 24 microbricks across in its shorter direction; smaller, coloured pieces |
| a round window too small for a picture, or Geometric asked | a grid of quarries cut by the circle, coloured as their own mirror image (it was rings and spokes, a rose window's layout, until the user had that removed on 2026-11-24: Cathedral draws a real rose window) |
| a box's face too small for a picture | square quarries in a lead grid |
| an arched window or an outline too small for a picture | a grid of quarries, coloured as their own mirror image |
| a greenhouse, a spline's band | stripes along the curve to start; or across it; or random pieces three times as long round the curve as along the depth, so that the colour changes come mostly where the surface is straight and the curve stays smooth |
| a ring | a grid of quarries cut by the ring, coloured as their own mirror image |
| a sphere or a dome | the plain geodesic frame and panes, each pane one colour |

The subjects are drawn by rule: **Cathedral**, a great rose window's
tracery; **Grisaille**, white quarries with ornament leaded over them;
**Geometric**, coloured pieces, random or striped; and **Rose**, the
original rose flower (see below). A picture of a thing, from a prompt or
a file, is laid by the [Canvas](#canvas) instead, on any of these forms'
flat faces: a Canvas made see-through is a picture in glass. A picture's parts are coloured
in the shares of real windows and cut into pieces as real glass is: pieces
about the **Piece size**, twice as long as wide, lying along the drawing,
with lead along every edge between two pieces, so that every change of
colour is on a lead line. On a box each face has a picture of its own.

**Cathedral** is a great rose window's tracery, set out with compass and
rule as a mason sets it out: a medallion at the middle, one or two rings
of radiating lights, the inner outline (a stone circle bounding them) and
a band round the rim. Each seed is a different design: it chooses the
spokes (8 to 24), the medallion (a foil, a rosette of petals or a crown
of roundels round a boss), wheel or petal lights, their heads (round,
pointed, trefoil, or two lights with a roundel over them), a second ring
(lights doubling the spokes, or roundels), what fills the spandrels
between the heads (glass, a roundel or a trefoil), the rim (roundels
touching, with trefoils between them; a chain of large and small
roundels; or an arcade of small lights) and the foil in the rim's
roundels (none, or 3 to 6 lobes). Every opening is a rounded or pointed
shape, down to the middle: there are no rows of squares. Any two of 16 seeds in
a row differ in at least two of these choices, so Another always shows a
different window. The rose is exactly its own mirror image and the same
copy after copy round; pieces that are copies of each other share a
colour (or two colours in turn round a ring), and parts side by side are
apart. It is led by deep blue and violet, with ruby, gold and emerald for
its figures. Its tracery is drawn as lines a lead
wide, so that the glass leads the window (about a quarter to a third of a
round window's face is lead and stone); a foil's cusps are glass. A
light is one lancet; a larger one has a roundel in its head over a
smaller lancet, and the smaller lancet is glazed with a mosaic of small
roundels and curved diamonds where it has room (a place a picture may
later fill); a petal holds a roundel. Nothing is cut across in rows. Its lead is a layer of its own in front of the glass, each
line a cell wide along the grid, laid in ramps and wedges along every
curve and slope (stretched along a run of one slope) instead of steps of
cubes, the glass showing through each wedge's open half. It has no
Border: the window's rim is its border. A larger window has more of its
design: a piece needs 4 microbricks of glass across and a figure (a
foil's lobe, a roundel, a jewel) 6, and a smaller window leaves the
finest out (foils, the spandrels' roundels, the roundels in the lights'
heads and the petals, twin heads, the doubled lights, the second ring,
half the spokes) rather than drawing it smaller;
the line under the Subject says what is left out and from what size
across it has it all. On a filled arch the **Window type** chooses
**Lancets** (the usual), Gothic tracery: the arch splits into two arches,
each again into two, up to eight lancets as it grows, with a roundel
over each two (a crown of roundels or a quatrefoil) and the rose in the
first, the arches' curved bars joining everything with no flat transom;
each lancet has a border and the mosaic; or **Rose alone**, on glazed
ground of roundels. A thicker window (**Thickness**) has its tracery in
stepped orders: its stone half a cell wider each side for each slice
that stands proud of the glass past the first, and each slice out from
the glass holding less of it, as a moulded arch's orders step back to
the glass. At the usual thickness of 3 it builds as before.

A grisaille on a round window under about 54 across has no room for its
scroll, and a line under the Subject says so and from what size across
it has it.

**Rose** is the rose window as it was first drawn: a flower of petals
about a gold middle on clear glass, a band of ruby and gold medallions
round it, in a tall window at the head over a stem and leaves, and gold
flowers in a box's corners, on a blue ground cut in pieces of every
shape. It is in its own colours, so Colours doesn't change it.

| Setting | What it does |
|---|---|
| **Kind** | **Plain** or **Stained Glass** |
| **Subject** | **Any** (the usual: Cathedral or coloured pieces, as the seed chooses, where there is room for a picture, and coloured pieces where not; the line under it names the one chosen), **Cathedral**, **Geometric** (coloured pieces), **Grisaille** or **Rose** (the original rose flower). Shown only on a form with a flat face for a picture. |
| **Window type** | for Cathedral on a filled arch: **Rose over lancets** (the usual) or **Rose alone** |
| **Lower arches' height** | for Rose over lancets on a tall arch: how high the two arches under the rose stand, 0 to 100%. 100: they spring where the main arch does and the rose is as small as that leaves it; lower pushes them down and gives the rose more room and detail; 0: the rose is as wide as the arch (in a short window the lancets are then cut at the sill). 60, the usual, is the window as it was before the setting. |
| **Pattern** | under Geometric: **Random** or **Striped** (see below) |
| **Direction** | for stripes: **Along the curve** or **Across the curve** on a band; **Upright**, **Level** or **Diagonal** on a flat window. A dome's stripes are rings, with no direction. |
| **Piece size** | about how large each piece of glass is, 4 to 32 microbricks: a window's quarries, the pieces a picture's sky and ground are cut into. Along a curve a piece is three times as long. |
| **Lead width** | how wide the lead round each piece is, 1 to 3 microbricks. A lead of 1 parts every two pieces at any angle. Across a greenhouse's curve it is at least 2, as a bar at an angle is. |
| **Colours** | how many glasses of the set coloured pieces and stripes are drawn from, 2 to 8; the first four are blue, red, green and gold. Stripes use every one. Shown for coloured pieces and stripes; a picture colours by its shares. |
| **Border** | how wide a picture's border of pieces is, 0 to 8 microbricks: square with gold corners on a box's face, cut by the angle round a round or arched window. Shown for a picture but Cathedral. |
| **Seed** and **Another** | which pattern or picture; Another draws the next and moves the colours on to the next set |
| **Transparency** | for plain and stained glass alike: how see-through every pane is, 0 (glass not seen through) to 10 (wholly clear), the game's steps of glass; 5 is the usual. It sets every pane over its colour's own alpha; the lead and the frame stay solid. |

A change of **Colours** or **Transparency** colours the
bricks the window has and fits none: the pieces stay where they are and
only their colours change, in a millisecond or so where fitting a large
window again took up to three seconds. One Ctrl + Z puts the colours
back the same way. A Cathedral, whose glass under its lead's own layer
lies part to part, is built again for a change of Colours, since two
neighbouring parts of one colour join into fewer bricks; so is a change
of **Seed**, which moves the pieces.

On a sphere or a dome the plain kind's **Pane width**, **Post width**,
**Rail width** and **Corners per window** still lay the frame, and there
is no Subject, Piece size, Lead width or Border: the panel says that each
pane is one colour. Everywhere else stained glass hides the plain kind's
pane and bar sliders, which would change nothing.

**Geometric** has a **Pattern**: **Random**, each piece its own colour
from the seed, or **Striped**, stripes a piece wide with lead between
them. The stripes use every colour of the set, in an order drawn from the
seed that never puts one colour on two stripes side by side and has no
fixed cycle to see; **Another** gives another order, and more colours
more variety. **Direction** says which way they run: on a greenhouse or
a spline's band, **Along the curve** (each stripe follows the curve, as a
rib does) or **Across the curve**; on a flat window **Upright**,
**Level** or **Diagonal** at 45 degrees, slanting left or right by the
seed. Diagonal stripes are for flat windows alone: a band asked for them
is striped along its curve, the Direction set to Along, and a line says
why. On a dome, stripes are rings of whole panes by height, so its frame
and panes are its plain ones still. A greenhouse or a band starts
Geometric, Striped, Along when Stained Glass is chosen; a dome starts
random, and Any picks a band's stripes and any other form's random
pieces.

A picture asked for where none can be drawn is built as coloured pieces,
the **Subject** is set to **Geometric**, and a line under it says what
was built and why: a face under 24 microbricks across, or a form with no
flat face for a picture (a dome, a band, a ring). The line stays until
the form's size or the Subject changes. MCP tells the same as
`glass_set_because`, and the subject drawn as `glass_subject_used`.

### Canvas

**Canvas**, in the **Texture** list, lays a picture on a form's flat
faces in bricks, one microbrick a cell. It turns any picture into bricks,
so it is a texture of its own rather than a kind of glass: the user,
2026-11-23, "It is an image to bricks converter, so it belongs in a
different place". It is offered on the four forms that can have a flat
face, the Arch, Cube, Circle and Spline, and on no other.

Every flat face of the form gets a canvas of its own, as long as it is
large enough to show a picture. The user asked for this on 2026-11-24:
"each face gets a canvas, assuming it is beyond the minimum length,
width, and height".

| The form | The faces with a canvas |
|---|---|
| a cube | the faces across its shortest length always; each of its other faces whose opening, inside a frame 3 microbricks wide, is at least 8 microbricks each way, so a box 14 or more each way has a canvas on all six |
| a filled arch | the arch's front and back, inside its band |
| a circle | the circle's front and back, inside its rim |
| a spline's filled outline | the outline's two faces, the spline lying flat in one plane |

Choosing Canvas on an arch, a circle or a spline ticks **Fill**, since
an unfilled one has no face, and raises **Depth** to 3; on a cube it
raises **Thickness** to 3. Both go back when another texture is chosen.
A frame runs round each face: a microbrick wide on an arch, a circle or
a spline, and 3 on a box, where each face's frame is the edge of the
faces beside it. The picture is a single
layer of microbricks, the pane, set 2 microbricks in from the face, so
that the frame stands 2 microbricks proud of it at the sides: the user
asked that "the canvas remains 2-4 microbricks indented into the face
with borders at the sides" however deep the form is made. A form 6 or
more microbricks deep has a pane 2 in from each of its two faces, each
drawn the right way round from its own side; at a depth of 4 the two
panes are 1 in. A form 3 or 5 deep has one pane, at the middle of the
depth, seen from both sides; it reads the right way round from the
front, the right or the top. Where an edge in the picture is cut on the slant (in
the Geometrize style, below), both halves of the cut are in the pane's
one layer, so the face stays flush.

The picture comes from the generator on this computer, from what you
type in **Prompt** (see [generator.md](generator.md)), or from a PNG or
JPG file dropped or pasted on the editor. Either is saved with the form,
so a saved Canvas opens without the generator. Until there is a picture
the face is one off-white colour, as a primed canvas is. Taking the
Canvas off keeps the picture with the form, and choosing Canvas again
brings it back.

The picture covers each face from its middle, keeping its proportions,
so whatever reaches past the face's proportions is cut off at two
sides. Nothing is cut out of the picture: use a picture of what the face
should show alone, flat and seen from in front. **Style** then chooses
how the picture becomes bricks.

- **Pixels**, the style a Canvas starts in, lays the picture in square
  blocks of microbricks. Each block is one colour, the mean of the part
  of the picture it covers, so it is the colour that part shows from a
  few steps away. **Block size** sets how wide the blocks are, from 1
  microbrick (at first: every microbrick its own colour) to 21. The
  blocks are centred on the face, so where the face is not a whole number
  of blocks wide, the blocks its edges cut are cut alike at both sides,
  and a picture that is its own mirror image is laid as a face that is
  too. (A block of an even width on a face of an odd width cannot be
  centred in whole microbricks; its two edge blocks then differ by one.)
  Blocks of one colour are joined into larger bricks, and nothing is cut
  on the slant, so a Pixels face is plain cubes and rectangles. The user
  asked for this as the fallback: "trivial pixelation at decreasing
  resolutions".
- **Geometrize** redraws the picture as flat-colour shapes first, the
  way the geometrize program does, and then lays those shapes on the
  face. Each colour of the redrawn picture becomes a patch of
  microbricks, in the mean colour of the picture over the part of it the
  patch shows. Where two patches meet on a slant, the microbricks along
  the edge are cut corner to corner, one colour on each side of the cut,
  as a wedge in a single microbrick or as a pair of stretched ramps along
  a run of them; where a patch has a square corner, the corner stays
  square. The rest of each patch is filled with rectangles of its own
  colour, and no rectangle crosses into another patch. The user asked
  for this on 2026-11-24, saying that "stylizing instead of simply
  blurring the bitmap would result in a more interesting cuts of larger
  rectangle/triangle patches". **Detail** sets how many shapes the
  picture is redrawn with for the size of the face: for each 100 by 100
  microbricks of face, 20 at Detail 0 and a quarter more each step, about
  290 at 12 and 1,730 at 20 (at least 8 and at most 5,000 on any face).
  So a Detail looks as fine on a face 34 across, which at 12 is a few
  dozen bold patches, as on one 200 across, which is about 1,160 smaller
  ones. More shapes follow the picture more closely and take longer to
  find. **Shapes** chooses which shapes are used.

How each style is made is in [algorithm.md](algorithm.md), section 7.14,
"The Canvas: a face drawn from a picture".

| Setting | What it does |
|---|---|
| **Prompt**, **Preset**, **Seed**, **Generate** | what the picture shows, a list of ready prompts, which of the generator's pictures, and the button that asks for one, with a bar while it is drawn and **Cancel** to stop it |
| **Style** | Pixels (at first) or Geometrize, as above. |
| **Shapes** | shown for Geometrize only: the shapes the picture is redrawn with. Rotated rectangles and triangles with thin bars (at first), triangles, rectangles, rotated rectangles, ellipses, rotated ellipses, circles, or all six of geometrize's. Triangles and rotated rectangles follow slanted edges; the bars, a microbrick or two wide, are tried once the first 100 shapes have blocked in the picture's areas, and draw its thin lines, such as a stained-glass picture's lead; rectangles alone lose slanted edges; ellipses and circles give rounded blobs. |
| **Block size** | shown for Pixels only, once there is a picture: 1 to 21 microbricks, 1 at first. |
| **Detail** | shown for Geometrize only, once there is a picture: 0 to 20, the number of shapes for the face's size (12 at first: about 290 on a face 100 microbricks across, about 100 on one 34 across). |
| **One picture per face** | off at first. On, each face can have a picture of its own (see below). |
| **Transparency** | 0 to 10, 0 at first: how see-through the picture is. At 0 its bricks are plain bricks in the picture's colours; from 1 to 10 they are the game's glass, from barely see-through to wholly clear. The frame stays solid. |

Each style has its own slider (the user's choice of 2026-11-24): Block
size gives Pixels' blocks in microbricks as they are, and Detail stays
Geometrize's alone. The shapes for a face 100 across take about a fifth
of a second to find, and for one 200 across at Detail 12 under a second.

The user asked that "the transparency of the canvas can then be adjusted
from opaque to fully transparent". A change of **Transparency** changes
no brick, only the colour each brick is drawn and written in, so nothing
is built again, and one Ctrl + Z puts it back the same way. A change of
**Style**, **Shapes**, **Block size** or **Detail** changes the bricks,
so the Canvas is built again. The shapes Geometrize finds for a picture are kept with it,
so going down in Detail uses the first of them again and is quick, and
going up continues the search where it stopped.

**One picture per face** gives each face its own picture, as the user
asked on 2026-11-24 ("a mode which lets you assign a different canvas
image per face"). Ticked, the panel lists the faces the form has now,
each with its size and whether it shows its own picture or the form's.
Click a face to choose it; **Generate**, a dropped or pasted file and
MCP then give the picture to that face. A face given no picture of its
own shows the form's, and **Show the form's picture on the front face**
(or whichever face is chosen) takes a face's own picture away. The list
is drawn afresh as the form changes, so a face that grows too small for
a canvas leaves it at once and one that grows large enough appears. A
face's own picture is kept while its face is gone, listed under "Kept
for faces with no room now", and comes back with the face. Unticked,
every face shows the form's picture again; the faces' own pictures are
kept for when it is ticked.

A large face keeps more of a picture than a small one, since each cell
covers less of it. A picture with fine lines needs a larger face than a
bold one to keep all its shapes. Once a Canvas has both a picture and a
face, the editor measures the least size across at which the face keeps
them all, in a second or less, behind the window. A smaller face is still built from the
picture, at its own coarser resolution, and a line under the controls
says so in three parts: "This face is 41 across; the picture keeps all
its shapes from 107 across, so finer shapes and lines merge. Set Radius
to 53 or more for the full picture." MCP gives the same as
`canvas_picture`'s `keeps_all_shapes_from` and `coarser_because`.

A dropped picture is read behind the window, with a bar named "Reading"
and the file's name, and then the Canvas is built with its own bar: a
photograph of 3000 by 3000 pixels takes about a second to read, decode
and measure, and the window does not freeze meanwhile. A picture is kept
at 640 pixels along its longer side, enough for three pixels a
microbrick on a face 200 across.

A change that leaves a Canvas with no flat face is not built as asked:
the editor sets the form to what it can build, and a line under the
Texture list says why, what it means and what to set. Unticking Fill on
a circle with a Canvas ticks it again: "A ring has no flat face for a
Canvas: the picture is laid on a filled circle. Fill is ticked; for a
ring, set Texture to none first." An arch or a spline made unfilled, or
a round tube, has its Texture set to none, with the picture kept for
when Canvas is chosen again. MCP tells the same as `canvas_set_because`.

A Canvas comes in two colours: its frame's, a dark walnut at first, and
its face's, which a picture's bricks replace with their own. With a
picture, the face's colour is the picture's mean.

## Plants

**Plant** grows a tree, a bush or a flower: a pine, a palm or an oak; a
beech; a boxwood bush, a hedge or a hydrangea; peonies, sunflowers,
tulips or petunias; a stand of reeds; a cactus or a succulent; a
mushroom or a bracket fungus; a climbing vine; the jungle's kapok,
banana, tree fern, bamboo, liana, monstera, elephant ear, hibiscus, bird
of paradise, heliconia and orchid; or a plant in a pot. They are one
form with a **Kind** because they are set and coloured the same way: a
height, a spread, three settings and a seed. Each kind is grown by a
method of its own, from the facts of how that plant grows: how they are
made is in [algorithm.md](algorithm.md), section 7.10.

A kind is chosen in two lists. **Category** is Bush, Cacti & succulents,
Climbers, Flower, Fungi, Potted or Tree, and **Kind** lists that category's kinds.
Both lists are alphabetical. A category keeps the kind last chosen in it,
so going back to Tree finds the tree you had. The reeds are a bush, the
yucca is in Cacti & succulents, and Climbers holds the climbing vine and
the liana.

<img src="images/tree-pine-decorated.png" width="330" alt="A pine with a gold star on its leader and red and gold baubles under the ends of its boughs"> <img src="images/tree-oak-autumn.png" width="330" alt="An oak in its early autumn colours: gold leaves in clumps, orange in their shade, on dark spreading limbs">

| Kind | What it is |
|---|---|
| **Pine** | a spruce, the Christmas tree: a straight stem with tiers of drooping boughs that shorten to one pointed leader, each bough a flat spray of side shoots |
| **Palm** | a coconut palm: a slender, ringed, eight-sided trunk, slightly swollen at the foot, that leans and curves upright, and one crown of arching fronds with a row of leaflets down each side |
| **Oak** | an oak grown in the open: a short thick trunk, flared at the foot, dividing into heavy crooked limbs that spread wide and fork again and again, with leaves in separate masses at the ends of the branches |
| **Boxwood bush** | a dense rounded evergreen: a closed, lumpy mound of leaves on several short stems |
| **Beech tree** | a smooth grey trunk carrying on up through a tall, dense, oval crown of flat layers of leaves |
| **Hedge** | the boxwood clipped to a wall that follows a line you shape, a little narrower at the top, with stems showing at its foot |
| **Hydrangea** | a rounded bush of broad leaves carrying domed heads of small four-parted florets |
| **Peony** | a clump of leafy stems each with one bloom of many layered petals, which opens from a round bud to a full bowl |
| **Petunias** | a low mound of leaves covered in funnel-shaped flowers with darker throats, which can trail along the ground |
| **Reeds** | a stand of bulrushes with brown heads, or of plumed common reed, with long flopping leaves |
| **Sunflower** | a stout stem with heart-shaped leaves and a nodding head: a disc of seeds set by the golden angle, ringed with two rows of petals |
| **Tulip** | a cup of six petals in two rings on a bare stem, with strap-shaped leaves from the ground |
| **Single flower** | one large bloom with no plant under it, to set down as a centrepiece: a rose, a water lily or a gerbera, facing whichever way it is tilted and turned |

<img src="images/plant-peony.png" width="330" alt="Three pink peonies, full blown"> <img src="images/plant-sunflowers.png" width="330" alt="Three sunflowers of different heights facing the same way">

Every tree has a **Height** and a **Spread** (a palm's is its **Frond
length**), which the dot at its top and the dot at its side set too. Three
more settings mean something different for each kind.

**Size**, at the top of every plant's settings, makes the whole plant
larger or smaller at once. It reads as a percentage of the height its kind
starts at, so a new plant is at 100%. Moving it rewrites every length the
plant has in step: its height, its spread (a plant in a pot's width and
depth), the line a hedge or reeds lie along, and a trellis's microbricks
between slats. Each of those sliders then shows its new value, and a save
holds them as it always did, with no size of its own. Counts and the
settings in percent stay as they are, so the plant keeps its proportions.
A drag scales from the plant as the drag found it. A setting that reaches
its own least or most stays there, and a line under Size says which and
that the plant's proportions changed.

| Kind | A number | How full, 0 to 100% | How bent, 0 to 100% | Extras |
|---|---|---|---|---|
| Pine | **Tiers of boughs**, 4 to 40 | **Fullness**: more boughs, wider sprays | **Droop** of the boughs | **A star and baubles** |
| Palm | **Fronds**, 5 to 40 | **Leaflet length** | **Lean** of the trunk | **Coconuts** |
| Oak | **Main limbs**, 2 to 7 | **Foliage**: larger masses of leaves, less sky | **Gnarl**: how crooked the limbs are | **Bare** |
| Boxwood | **Stems**, 2 to 12 | **Density** of the canopy | **Looseness** of its outline | **Berries** |
| Beech | **Main limbs**, 3 to 9 | **Foliage** | **Crookedness** | **Bare** |
| Hedge | **Plants along it**, 1 to 40 | **Density** | **Looseness**: clipped to grown out | **Berries** |
| Hydrangea | **Flower heads**, 1 to 24 | **Leaves** | **Looseness** | none |
| Peony | **Stems in the clump**, 1 to 9 | **Petals and leaves** | **How open the bloom is**: bud to full blown | none |
| Petunias | **Flowers**, 3 to 80 | **Leaves** | **How far it trails** | none |
| Reeds | **Stems**, 1 to 120 | **Leaves** | **Sway** | **Feathery plumes** |
| Birch, Willow, Scots pine | **Main limbs**, 3 to 9 | **Foliage** | **Crookedness** | **Bare** |
| Cherry | **Main limbs**, 3 to 9 | **Blossom** | **Crookedness** | **Bare**, and **Fallen petals on the ground** |
| Date palm | **Fronds**, 8 to 60 | **Leaflet length** | **Lean** | **Dates** |
| Cypress | none | **Density** | **Looseness** | none |
| Yucca | **Blades**, 8 to 80 | **Blade width** | **Bend of the blades** | **In flower** |
| Daisies, Daffodils | **Flowers in the clump**, 1 to 20 | **Leaves** | not used | none |
| Bed of mixed flowers | **Flowers**, 2 to 40 | **Leaves** | **Unevenness** | none |
| Sunflower | **Flowers in the clump**, 1 to 12 | **Petal and leaf size** | **Nod of the head** | none |
| Tulip | **Flowers in the clump**, 1 to 12 | **Leaf size** | **How open the cup is** | none |
| Single flower | none | **Petals** | **How open it is**: a closed bud to full blown | **Sepals under it** |
| Saguaro | **Arms**, 0 to 8 | **Spines** | **Droop of the arms** | **Flowers and fruit** |
| Organ pipe cactus | **Stems**, 3 to 30 | **Spines** | **Splay** | **In flower** |
| Barrel cactus | **Ribs**, 8 to 40 | **Spine length** | **Lean** | **In flower** |
| Candelabra euphorbia | **Branches**, 4 to 40 | **Crown density** | **How far the branches run out** | **Flowers and capsules** |
| Prickly pear | **Pads**, 3 to 60 | **Pad size** | **Sprawl** | **Flowers and fruit** |
| Agave | **Leaves**, 8 to 60 | **Leaf width** | **Recurve of the leaves** | **In flower, on its mast** |
| Aloe | **Leaves**, 8 to 40 | **Leaf width** | **Spread of the leaves** | **In flower** |
| Fly agaric, Porcini | **How many**, 1 to 30 | **Warts** (the fly agaric) | none: each mushroom has its own stage | none |
| Chanterelle | **How many** | **Depth of the false gills** | **Waviness of the margin** | none |
| Bracket fungus | **Tiers**, 1 to 12 | **Thickness** | **Wavy edges** | **On a stump of its own** |
| Climbing vine | **Stems from its foot**, 1 to 12 | **Leaves** | **How far its stems wander** | **Small flowers** |

A pine is dressed as a Christmas tree with **Star**, **Baubles** (how
many, 0 for none), **Tinsel** (a garland wound round it, as tight to
the stem or as far out among the boughs as **How far out the tinsel
hangs** says: at 100% it lies on the ends of the boughs, and above that it
hangs clear of them) and **Lights**
(none, a string of lights, or candles on the ends of its boughs; 40 at
most). In the game the star, baubles and tinsel are the metallic
material and each light is a glowing brick with a small warm point light
on it. **Lights shine in the game** unticked keeps the glowing bricks
without the lights, which cost the game something to draw. The editor's
view shows metal and lights as plain coloured bricks.

Every tree (pine, palm, date palm, oak, beech, birch, willow, Scots pine,
cypress, cherry) also has **Trunk width**, from 10% to 200% of what is
usual for its kind and height. The limbs are thicker or thinner with the
trunk. A trunk is never made thinner than bricks can show, about three
microbricks through (a pine's and a cypress's thin to one higher up, and a
palm's is three or four), so a small tree reaches that least width above
10%: an oak 110 tall is 13 microbricks across at 100% and 3 at 10%. Bushes and flowers do not have it: their stems are
already the thinnest bricks can show.

An oak, a beech, a birch or a Scots pine has an **Ivy** box, and a kapok
a **Vines** box in its place. Ivy climbs the trunk and on up the main
limbs in leafy patches against the bark, a dark glossy green in every
season, lighter in spring. Vines are lianas: stems up the trunk's low
side, runs along the main limbs with leaves in the light, and stems
hanging from under them, some in loops. The box is there only on a tree
big enough to carry them: ivy on one 40 microbricks tall or more whose
trunk is 4 or more across at its foot (a birch's is 3 unless widened),
and vines on a kapok 70 tall or more. Other kinds have no box: a weeping
willow's curtains would hide ivy, a cherry is a garden tree kept clear,
a spruce's and a cypress's foliage reach the ground, and ivy does not
grow where palms and cacti do. A tree with ivy ticked that is then made
too small has it taken off, and a line under the settings says why until
its kind, height or trunk changes again. With the box ticked, **Ivy
growth** sets how far the ivy has grown, from a few strands at the foot
of the trunk at 0 to the whole trunk and every main limb, thicker, at
100; on a kapok, **Vine length** sets how far the vines run along the
limbs and how far they hang, to near the ground at 100. Both start at
50, the look the box had before, and moving them grows or cuts back the
same ivy or vines. Randomize sets them by each tree's age. See
[Ivy and vines](algorithm.md#ivy-and-vines).

A flower's **Spread** is half the width of its head, cup or bloom, and a
clump is as many flowers as you ask for, each its own height.

**Small flowers.** Daisies, daffodils, tulips, peonies, petunias and a
bed under 20 microbricks tall, and sunflowers under 32, are built at the
scale of the user's own small builds: stems one microbrick thick, leaves
two wide and one thick slanting up, and heads one or two microbricks
thick and two to four across, with a few low leaves at the foot in place
of the game's fern brick. A small sunflower's head faces sideways, a two
by two brown middle ringed with petals. They stand down to 6 microbricks
tall, and their Spread sets how far apart they stand. The bed's and the
sunflower's last colour sets are the user's own colours. A flower in a
pot is never built small.

<img src="images/plant-rose.png" width="330" alt="A single red rose, most of the way open, with green sepals under it"> <img src="images/plant-rose-lying.png" width="330" alt="The same rose tipped over on a short stem, with loose petals on the floor beside it">

A **Single flower** is one bloom, 48 microbricks across when full blown,
with settings of its own.

| Setting | What it does |
|---|---|
| **Flower** | A rose (a high-centred double rose: a furled heart, cupped petals in two tones, outer petals with rolled lips), a water lily (a star of pointed petals round yellow stamens) or a gerbera (two rows of rays round a disc). |
| **Petals** | How many: 10 to 30 for a rose, 14 to 36 for a water lily, 13, 21 or 34 rays in each row of a gerbera. |
| **How open it is** | From a closed bud, its outer petals wrapped over the inner, through half open to full blown. |
| **Tilt** | 0 to 90 degrees from facing straight up. At 90 the bloom lies on its side. |
| **Turn** | 0 to 359 degrees: which way round it is tipped. With no tilt it turns the bloom about its own middle. |
| **Sepals under it** | The green under the bloom: a rose's five sepals, which lie against the bud and turn back as it opens, a water lily's four, or a gerbera's bracts. |
| **A short length of stem** | For a cut flower laid down. |
| **Fallen petals beside it** | Three to five loose petals on the floor, on the side the bloom faces. |

**Spread** is half the bloom's width when full blown, and a bud of the
same spread is a third as wide. **Height** is how deep the bloom is. The
tilt and turn are grown into the bloom, so its bricks stay on the grid,
and it is set down on whatever part of it is lowest: it never sinks
below the floor of its point. Use them to lay a rose on a table at a
slant. The form's own quarter turns and a turned grid still apply on top
of them. Its colour sets are red, pink, white, yellow and cream edged
with red, and choosing a flower changes to the set that flower starts in
(a red rose, a white water lily, a yellow gerbera) unless you have
picked another. With **Leaves can be walked through in the game**
ticked, its petals and sepals are walked through and its stem is solid.

<img src="images/plant-waterlily.png" width="330" alt="A white water lily: pointed petals in a star round a yellow heart"> <img src="images/plant-gerbera.png" width="330" alt="A yellow gerbera from above: two rows of rays round a brown disc">

A hedge and a stand of reeds lie along a line. They
start with three yellow dots in a row: drag an end to lengthen it and the
middle one aside to bend it. **Sharp corners at its dots** runs it
straight from dot to dot with a corner at each, and reeds inside a closed
line fill it. **Closed loop** joins a line of three or more
points into a ring. The thickness is its own setting, with a dot out to
one side of the line, and changing it leaves the length alone.

<img src="images/plant-hedge-bent.png" width="330" alt="A hedge that follows a winding line through four points, with a level top all the way">

**Leaves can be walked through in the game** writes a plant's greenery
(leaves, needles, fronds, petals, berries, baubles) with collision off
and leaves its wood solid; it is unticked to begin with.

**Bare** shows an oak or a beech without its leaves, with twigs carried
on from every branch end. It is the same tree as in leaf. **Berries** on
a boxwood or hedge take the seventh colour of its set.

<img src="images/tree-oak-bare.png" width="330" alt="A bare oak: a thick flared trunk and heavy crooked limbs ending in short forking twigs"> <img src="images/plant-hedge.png" width="330" alt="A clipped hedge with red berries, five times as long as it is thick">

**Seed** is which plant of its kind: any whole number, each a different
one, and the same number is always the same plant. **Another** takes the
next number. The height, spread and other settings change the tree a seed
gives without making it a different tree.

**Colours** offers each kind's sets of colours: for a pine spruce green,
under snow, blue spruce and in frost; for a palm three; for an oak summer,
early autumn, late autumn and spring; for a peony pink, deep red, white, coral and blush; for a single flower red, pink, white, yellow and cream edged with red; for a hydrangea blue,
pink, white and blue running to pink; for a tulip six, one of them flamed. A tree is coloured **As the pattern
has it**, with a colour for each of its parts: the trunk, leaves, leaves
in shade, new growth, limbs, the top of a pine's boughs or the rib of a
frond or a flower's petals, and two for the extras, the blooms or the
seeds and heart of a flower. Change any of the eight under
[Colour](#colour) to make a set of your own. Under snow, the white is the
colour for the tops of the boughs.

A plant starts large, a pine 140 microbricks tall and a sunflower 90,
because its shoots, leaflets and petals are two microbricks thick at any
size and a small one has room for little else. At that size a tree is
17,000 to 40,000 bricks and a bush or a clump of flowers 6,000 to 9,000. A
tree builds in about a fifth of a second on a desktop's cores and in up to
a second on one core or in the browser. A plant is built at 1
microbrick, and one too large for that at the finest brick size that
fits (see [Brick size](#brick-size)), so the **Height** slider never
stops short. A tree can be turned, flipped, moved, joined to other forms and
put on a grid of its own like any form. It cannot be mirrored.

### Cacti and succulents

Eight kinds, the most distinct of the thirteen in the plan: the saguaro,
the organ pipe, the barrel and the candelabra euphorbia, each a ribbed
column; the prickly pear's flat pads; and the agave, aloe and yucca, each
a rosette. The echeveria was taken out on 2026-11-19, because its small
spoon leaves did not show in microbricks. Ribs are as many as a stem's girth can show, a cell
deep, and a stem too thin for them is smooth. The saguaro is drawn
thicker than life so that its ribs show. **Trunk**, on the yucca and the
aloe, stands the rosette on a trunk that forks into smaller rosettes: a
Joshua tree or a quiver tree.

### Fungi

The fly agaric, porcini, chanterelle and bracket fungus. The field
mushroom, morel, parasol, puffball and shaggy ink cap were taken out on
2026-11-19 for want of distinct shapes. A fungus is one
alone when **How many** is 1, and otherwise a troop scattered over the
ground, a few closer together here and there, with no cap touching
another. Each cap follows its mushroom's height. The dot sets how widely
a troop spreads, and a troop too many for it spreads wider on its own, so
How many works without the dot being moved. Each mushroom has its own
stage, from a button to an old open cap, near its troop's, which the seed
chooses. **Mushroom caps can be walked through** writes their caps and
gills with collision off in the game; their stems, rings and volvas stay
solid, as a tree's trunk does (the user, 2026-11-19), and so does a
bracket's stump. Each starts at about its
real size beside a player, who is 25 microbricks tall, so a microbrick is
about 7 cm: 6 to 8 microbricks tall, ankle to shin, with a cap 3 to 7
across. That is about life size for a bracket, twice life for a fly
agaric, and up to five times for a chanterelle, whose real cap
would be a microbrick or two and would not read. Under a cap 10 across a
mushroom has no ring. Built large, any of them is
a giant mushroom: gills under a cap from 10 microbricks across, warts as
pointed cones on a large fly agaric, and a cap over 40 across built as a
shell. A bracket fungus grows against the far (high y) side of its box,
so it can be set against a tree or a wall, or on a stump of its own.

### The climbing vine

The **Climbing vine**, in Climbers beside the liana, grows as the user's
Creeping Vine prefab does: one stem at its foot that branches as it
climbs, narrow for its lowest third and spreading widest between a half
and four fifths of its height, with leaves and small flowers all through
it. **Climbs** sets what it climbs: a wall just behind its dot, where it
lies flat against the wall's face, or a wooden post at its dot, round
which it winds and leans out.

### Jungle plants

Eleven plants of the tropical forest, grown at their real heights beside
a player 25 cells tall:

| Plant | Category | Height in a landscape (cells) | What it is |
|---|---|---|---|
| Kapok | Tree | 100 to 190 | a tall bole, level limbs and a wide flat crown, with plank buttresses flaring at its foot (**Bare** leaves it without leaves) |
| Banana | Tree | 40 to 62 | a clump of soft trunks under big paddle leaves, some torn: **Stems** 1 to 4, the mother plant and shorter suckers round it, each clear of the others (**A bunch of bananas** hangs fruit under the crown of each stem 0.7 of the tallest's height or more) |
| Tree fern | Tree | 42 to 75 | a thin trunk with a crown of arching fronds |
| Bamboo | Tree | 60 to 95 | a clump of tall canes with a ring at each node and sprays of leaves |
| Liana | Climbers | to just under a kapok's lowest limbs | woody stems hanging from a high limb down a trunk |
| Monstera | Bush | 16 to 30 | big leaves split from the edge |
| Elephant ear | Bush | 18 to 34 | huge heart-shaped leaves on long stalks |
| Hibiscus | Bush | 24 to 40 | a shrub with big open flowers |
| Bird of paradise | Flower | 16 to 26 | paddle leaves and orange and blue flowers shaped like a bird's head |
| Heliconia | Flower | 20 to 40 | red or yellow bracts like lobster claws |
| Orchid | Flower | 7 to 11 | a spray of flowers clinging to a trunk |

A banana's suckers stand a cell and a half clear of the mother's trunk
and of each other, at 0.75 to 0.9 of her height, then 0.55 to 0.7 and
0.35 to 0.5, as a mat of bananas is a mother, a daughter coming on and
younger suckers; their leaves keep to their outer side, where the light
is. One stem is the banana it was before the setting.

The kapok is kept the size of the other trees, since a real one would be
about 800 cells tall. The orchid and the liana grow against one face of
their box, which is set against a trunk: alone, they stand against an
imaginary one. Trunks, canes, stalks, roots and liana stems stop a player
in the game; leaves, fronds, bracts and flowers do not. Every leaf green
is bluer than a lawn's and lighter than the tropical ground, so the
plants stand apart from every climate's ground.

In a Tropical landscape, Randomize plants them in layers: a canopy of
kapoks (at least a third of the trees) and palms whose crowns may
overlap, an understorey of bananas, tree ferns and bamboo under and
between the crowns (a plant stands under a crown only if it is at most
half the tree's height), dense ground plants that may stand under crowns
too, lianas on the taller kapoks and orchids on kapoks and palms, set
into the bark of the trunk they climb. Lianas follow the Trees slider
and orchids the Flowers slider. No kind takes more than its share of its
group, and a jungle has room for 150 plants on a lawn of 50,000 cells,
and in proportion on a larger one.

### Potted

The Potted category holds the plants in pots: a **Potted plant**, a
**Hanging basket**, a **Window box**, and a **Trellis** in a planter with a
climber. The four were kinds of furniture
until 2026-11-18, and they build the same bricks they did. Each fills a box, as it did as furniture, set
by its **Height**, **Width** and **Depth** (a hanging basket's are
**Width, side to side** and **Width, front to back**: its bowl is as wide
each way as its box, round in a square box and oval in a long one). In
the view a dot along x sets the width alone and a dot along y the depth
alone, the box staying on its point. These settings of its own take the
place of the three a plant has:

| Setting | Which kinds | What it does |
|---|---|---|
| **Pot** | potted plant | terracotta with a saucer, glazed, a square planter on feet, or a tall planter; **Random** lets the seed pick, and shows which it picked |
| **Plant** | potted plant, hanging basket, window box | a yucca, a box ball, a hydrangea, peonies, tulips, daffodils, daisies, petunias, a cypress, a palm or a cherry tree; **None** leaves the pot empty; **Random** as for the pot |
| **Pot height** | potted plant, window box | in tenths of the whole: three tenths when left at 0, and nearly half for a tall planter |
| **Lattice** | trellis | square, diamond, or square with an arched top; **Random** as for the pot. A diamond lattice is laid in sloped bricks |
| **Microbricks between slats** | trellis | about a seventh of its width when left at 0 |
| **Climber** | trellis | ivy, a clematis, a climbing rose, wisteria, or none; **Random** as for the pot |
| **Coverage** | trellis | from a young plant with a few short stems to one that has nearly reached the top |

The plant keeps its own proportions and is grown as large as fits within
its container's footprint (the pot, the basket's bowl, or its own length of
the window box's trough) and the height above the soil. Whatever still
reaches further, the tip of a leaf or a trailing stem, is cut off 2
microbricks past the rim, so a few leaves hang over it and no flower
stands out beside the pot. Until 2026-11-19 the plant had the whole box,
which is wider than the pot, and tulips and daffodils stood out past the
pot and over the front of the trough. It is sized by its flowers, which keep
within the pot, while its leaves may hang 2 over the rim. Where growing
smaller no longer helps, a clump is grown with fewer flowers: a tulip alone
in a potted plant, a daffodil to each length of a window box. **Leaves
can be walked through in the game** writes the leaves and flowers with
their collision off.

<img src="images/furniture-pots.png" width="700" alt="Eleven potted plants in terracotta, glazed, square and tall pots, one of each plant">

**Another** on a trellis gives another trellis: with the next seed come
the lattice and the microbricks between slats that seed picks, and the
next of the pots' sets of colours (unless the colours are your own, made
in the colour buttons). The lists and sliders show the new settings. The
climber and its coverage are kept, though the climber's stems grow anew.

A trellis stands in its planter against the back of its box, so it can be
set flat against a wall. A square lattice is uprights with rails across in
front of them, and a diamond one is laths at 45 degrees each way inside a
frame, made of sloped bricks. The climber grows up it from the soil, and
the lattice always shows through.

<img src="images/furniture-trellis.png" width="700" alt="Six trellises seen from the front, from bare to overgrown, with square, diamond and arched lattices and ivy, clematis, roses and wisteria">

## Landscape

**Landscape** is a lawn: blades over a skin of soil, on ground that a
brush shapes, with water, reeds, cliffs and falls. Until 2026-11-18 it was
the Plant form's grass; it became a form of its own, with settings of its
own, and a save from before then is refused. It is the area inside its
yellow dots, four to begin with, 238 by 158 microbricks apart, so that
with its rounded edge it is about 216 by 144 and a hill raised in its
middle keeps its height under the slope at its edge. The
dots sit on its edge as built: drag them to shape it. **Area Size**
grows or shrinks the whole landscape at once: its dots and the touches of
its brush move out from their middle (or in) with their ranges, keeping
its shape and its heights; 100% is the size it was laid out at, from 25%
to 400%. **Curviness** sets
how curvy the edge is: at 0% it runs straight from dot to dot with square
corners; up to 30% the corners round off, the edge passing inside them,
so a corner's dot sits in from where the square corner was; past that
the edge wobbles in and out by up to six microbricks, by the seed. A new
lawn starts at 50%, rounded and a little irregular. (Until 2026-11-19 a lawn was a strip **Reach to
each side** wide along a line of dots, or a filled outline with ticks for
that and for sharp corners. A strip given to MCP, or another form's
dots made a landscape, is the same area inside dots of its own round it.)
**Grass coverage** is how much of its level grass has tufts of blades
standing on the plates: 0% is bare studded plates, 100% a tuft at every
place one can stand. **Blade length** is how long the blades are (shown
while there are tufts), and **Seed** which tufts and stones it has on the
same ground. Its ground is shaped with a
brush:

- Choose **Elevation** or **Flatten** and a **Range**, then Alt + click
  on the grass. Each click is one touch.
- With **Elevation**, keep the button down and drag: up the screen raises
  the ground there and down the screen lowers it, in every view, the view
  straight down included. Across the ground the touch follows the cursor;
  looking down, it rises or falls by twice the cursor's travel at the
  touch. The touch keeps the height it has when you let go.
- **Flatten** brings the ground to the height it has where you click.
- **Sharp edge** makes the touch a table, a pit or a terrace with steep
  sides: it does all it does out to a narrow band at the edge of its
  range. It is a setting of the brush, for touches still to be made.
- A touch leaves an orange dot. Drag it up or down to change how far it
  raises or lowers the ground, or the level it flattens to. Alt +
  right-click takes it off.
- Randomize's rivers and ponds have blue dots, on the lawn's level: a
  river's control points, a pond's middle and the sixteen points of its
  shore. Click one and the river's line, or the pond's shore, shows as
  small light-blue dots. Drag a river's dot over the ground and the river
  bends through it, its bed, banks and water following, as a Spline's
  point bends the Spline; drag a shore dot and the shore goes out or in
  along its own way from the pond's middle; drag a pond's middle and the
  pond moves. A river that runs into a pond stays in it: dragged out, the
  pond's shore comes out to meet it; the pond moved or its shore brought
  in, the river's end comes along. Each drag is one undo. The panel
  changes such a dot's reach and depth, not its kind. Over MCP,
  `move_pull_point` with `to` does the same.
- **Change a touch already made** puts the last touch in the panel, with
  its **Height** (below 0 for a hollow), or for a flattening touch its
  **Level**. **Next** steps through the touches, and **Done** goes back to
  the brush's own settings.
- After Alt + click, keep the button down and hold Ctrl as well to paint a
  stroke: the same touch, at the height you dragged the first to, is made
  again every 0.4 of its range as you move.
- A patch takes 480 touches (Randomize's landscapes use up to about 190,
  each pond its touch and 16 points of its shore).
- **Foliage Brush** (tick it under the brush) makes Alt + drag paint
  instead of shape, over the brush's **Range**: **Type** Grass thickens
  the tufts to **Intensity** (a stroke of touches that leave the ground as
  it is); Fungi, Tree and Flower set down plants of the **Climate**'s
  kinds of that type as the brush passes, on the ground, spaced and
  coloured as Randomize sets them, more densely at a higher Intensity.
  **Remove** thins the tufts to none, or takes away the plants of the type
  the brush reaches. Each stroke is one step to undo.
- **Elevation** dragged down goes below the lawn's own level. A hollow deeper than
  **Water stands this far below it** is a pond: the grass thins at its
  bank, then sand, then the pond's bed with a few stones, and water to
  the level. **Reeds round the water** sets how thickly reeds stand at
  its margin. Set the water to 0 for a dry hollow. A hollow open to the
  landscape's edge is full to the lowest point of its rim, and the
  water runs over the rim there as a waterfall: down the edge's slope to
  the landscape's foot, landing in white water and a small pool; down the
  wall to the foot where the edge is a wall; off the rock's edge into the
  air on a floating island. The ground dug from the pond to that point is
  a channel as wide as a stream (by **River width**) with the pond's water
  in it, level with the pond, cut down where the ground is within two
  microbricks of the water, so the water is unbroken from the pond to the
  fall, and the fall is as wide as the water that reaches the edge, down
  a slope as well; where no water reaches the edge, nothing falls. A
  channel dug with the brush must go through a sloped edge's bank, which
  otherwise holds the water in. The beach goes down with the
  water, and the grass and reeds round the hollow go by the water that is
  there. A hollow dug below the
  lawn's level takes the landscape's edge down with it: the edge comes down
  to the deepest bed, so that the lowest brick, which the game sets a build
  on, is the edge's foot and nothing hangs above the ground. With the
  edge sloped, the slope goes on past the outline down to that depth, and
  the landscape grows outward by it: lower the ground and it spreads, and
  its dots move out with it, so that they are always its real edge. The
  grown slope is landscape like the rest: the brush raises and lowers it,
  and Randomize and its plants may use it. **Max depth**, 4 to 80
  microbricks (24 for a new lawn),
  is as deep as the brush and Randomize may dig, and so caps how far the
  landscape grows: no further than Max depth over the slope. Dug deeper,
  the ground stops at Max depth, and a note under the slider says how
  deep the brush digs and where the ground stopped. Water that would run
  off down the slope does not stand, and none stands on the grown slope. Without the slope, the soil
  at the outline is a wall down to the deepest bed.
- **Raised ponds, with streams and waterfalls** lets a hollow on raised
  ground hold water of its own. Raise a hill, lower a hollow into its
  top, and dig another hollow beside the hill: the hollow on the
  hill holds a pond as far below its rim as the lower pond is below the
  lawn, and a stream three cells wide steps down from it to the nearest
  water that stands lower. Each raised pond stands at its own height,
  which follows the ground, and no height is typed. A raised pond with
  no lower water it can run down to has no stream.
- Where the stream's way is a cliff it goes over as a waterfall: a notch
  in the lip, a sheet of water down the rock, and white water where it
  lands. A table made with **Sharp edge**, a hollow near its rim and a
  hollow in the low ground beside it make one. Streams and falls are
  frozen with the ponds.
- **Cliffs**, 0 to 3, sets how readily steep ground is a cliff. Past a
  first steepness the ground is bare soil in two browns, and past a
  second it is grey rock in level beds with ledges: 52 and 68 degrees at
  1, 45 and 61 at 2, 36 and 53 at 3. The grass thins as the ground
  steepens. A new lawn starts at 2, and at 0 grass grows on any slope.
- **Floating island** makes the landscape an island in the air: in place
  of the slope at its edge, a rocky underside of lumps, ridges and one to
  three hanging tips, interlocking where they meet, craggy all over, with
  a band of soil under the grass and rock in level beds of three greys
  below. The seed shapes it. **Protrusion**, 10% to 150%, sets how far it
  hangs, as a share of the island's narrower width (50% to begin with).
  The top is the lawn's own with no slope at its edge, and it floats on
  purpose: its edge is not brought down to its lowest brick. The rock is
  laid in beds that join into slabs, not a brick for each microbrick.
- **Roughness**, 0 to 100%, makes raised and dug ground rough. Smooth, a
  hill's flank steps down a microbrick at a time in an even staircase.
  Rough, the flank is broken into terraces with steps of one to four
  microbricks and treads of uneven widths, with lumps and dips on them,
  all changing round the hill; the higher the setting, the more. Level
  ground stays level, and cliffs stand where the brush made the ground
  steep, as they do when smooth. It goes by the lawn's seed, so the same
  seed is the same ground. A new lawn starts at 40%.
- **Slope down to the ground at the edges**, ticked for a new lawn,
  brings the ground down to the floor at the outline, so raised ground
  meets the world on a bank and does not stand on a wall of soil.
  **Edge slope** sets how steep the bank is, from 25% (one microbrick
  down for four across) through 100% (45 degrees) to 1000% (near
  vertical), and is 50% to begin with. Above 100% a player cannot walk up
  it, and steeper banks grow the landscape by less when the ground is
  lowered.
  The bank reaches in as far as the ground is high divided by the slope:
  32 microbricks under ground raised 16, at 50%. The brush and Randomize
  shape the ground as before, and the bank is laid over what they make,
  so a hill near the edge is brought down to meet it. A hollow cut by the
  outline rises to the floor there, and its water stays a bank's width
  in. At 50% the bank keeps its grass; at 100% it is bare soil where
  **Cliffs** is 3. On a narrow strip the bank also limits how high the
  middle can be: a lawn 40 across holds a hill 10 high at 50%. A new
  lawn is about 216 by 144, and keeps a hill 20 high in its middle at its full
  height. Untick it to keep the ground at its height to the edge, as every
  lawn did before 2026-11-18.
- **Randomize** makes the lawn a landscape in one press. Its ground is
  sculpted afresh, in place of any touches it has: a terrain of rolling
  hills, ridges, valleys and lowlands as broad as the landscape, its
  largest hills about half the landscape across; a table of rock with a
  pond on it and a waterfall over its side to a pond below; a river along
  the valleys from that pond to the edge; and two to six ponds as the
  patch has room for, tarns high in the hills near lower water and meres
  in the lowlands, each with an outline of bays and spits.
  Plants
  are set where each belongs, as forms of their own that you can pick,
  move, change or delete. **Climate** chooses which, and the ground's
  colours with them, one list: Temperate (broadleaf trees and pines,
  boxwood and hydrangea, garden flowers, and fungi in the shade of the
  trees they live with, with brackets on large trunks), Autumn, Dry
  grassland, Meadow and Winter (the same plants, autumn's trees in their
  autumn colours, winter's pines under snow with no flowers and the pond
  frozen), Mediterranean (cypress and date palm, yucca, agave, prickly
  pear), Desert (saguaro, candelabra and Joshua trees, cacti) or Tropical
  (a jungle in layers: kapoks and palms, bananas, tree ferns and bamboo,
  ground plants, lianas and orchids; see [Jungle plants](#jungle-plants)). The ground takes the
  climate's colours as soon as it is chosen: sand over sand-toned soil
  and red sandstone in the desert, a dry olive green and pale limestone by
  the Mediterranean, a deep dark green in the tropics, and the Lawn
  colours in the temperate. Colours of your own are replaced too, and a
  line under the list says so; change them again in the colours after. A
  lawn saved with its colours in one of grass's sets opens as that set's
  climate (Winter frozen); one in colours of its own keeps its climate and
  its colours. A landscape Randomize planted is planted again when its
  climate changes, with the new climate's plants in its colours, on the
  same ground and from the same seed: the plants Randomize set that you
  have not changed are replaced, and the rest stay. One Ctrl + Z takes
  back the climate and the planting together. A bare lawn only takes the
  colours. Each climate's ground is
  chosen to stand apart from its plants. Every plant is coloured from its
  climate's own sets for its kind, one chosen by its seed where the
  climate has several: early or late autumn gold on an oak in Autumn, a
  copper beech now and then in summer, a spruce or a blue spruce, and
  under snow or in frost in Winter. The trees are of all ages, saplings
  to broad veterans, the youngest at the edges of their groves, each its
  own height, width for its height and trunk; a tree crowded among others
  is sparser, one on a slope crookeder, and a palm leans on a slope and
  over water. A banana grows as a clump of one to four stems (one 1 time
  in 5, two 7 in 20, three 3 in 10, four 3 in 20). A share of them have their extras (fruit on palms and
  bananas, flowers on cacti, now and then a bare tree, more of them in
  Autumn) and ivy or vines (see the plant's **Ivy** box). Like grows by like: trees in groves, bushes in
  clumps and short rows, flowers in drifts, each mostly of one kind with
  the kinds that grow beside it among them. No plant stands in water or
  reaches over it: a tree's trunk and any other plant's leaves at the
  ground keep off a river or a pond. Each plant has its own seed,
  size, colours, fullness and count. **Trees**, **Bushes**, **Flowers**
  and **Fungi** set how thickly each group grows: each is its share of
  what 100% plants there, so 20% is a fifth of the trees of 100%, chosen
  evenly over the lawn, and the other groups keep their room; a lawn saved
  with one Foliage density gives it to all four. A table under them, a
  row each with a **Min** and a **Max** column, bounds what varies from
  plant to plant: **Tree height** (in microbricks, 34 to 130 to start, for
  every kind: a sapling is near the least and a veteran near the most,
  and a small landscape's trees stop short of the most, in scale with it;
  a kapok stands in the top third, over the palms), **Trunk width** (70%
  to 150%, young trees slender and old ones thick), **Palm lean** (40% to
  100% of a palm's Bend, which at 100% leans some 42 degrees, as a palm
  grown out over a beach; a palm on a slope or by water leans the more),
  **Ivy growth** (10% to 100%) and **Vine length** (30% to 85%), each by
  the tree's age. Dragging a Min over its Max takes the Max with it, and
  the other way round. **Grass** sets **Grass coverage**
  at each press to about itself, up to ten either way (0 and 100
  exactly). **Terrain height** (0% to 400%, 100% at the start) sets how
  high the terrain stands: at 100% its highest ground is about 26
  microbricks on the lawn a landscape starts at, 57 at 500 by 400 and
  103 at 1000 by 800, gentler still for its size on a smaller lawn (about
  6 on one 80 by 60), and 0% is level ground. Its lowlands slope gently and its
  hollows drain by valleys, so no part of it is a level floor. Its breadth goes by the
  landscape's size, so a larger landscape has larger hills and no slider
  caps them; **Roughness** breaks their flanks into terraces, **Cliffs**
  makes their steep sides soil and rock, and **Edge slope** brings them
  down to the floor at the edge, as on any ground.
  These, with **Pond size**, are under **Randomization
  Settings** in the panel, since they change nothing until the next
  press. Randomize digs its rivers and ponds as deep as **River depth**
  and **Pond depth** say, and leaves those sliders as they are. Up to 80 plants and about
  260,000 bricks on a lawn of 50,000 cells (a lawn 180 by 120 has a
  little less), and in proportion on a larger one, so that a large lawn
  is planted as thickly. Where the plants found room for would be more
  bricks than that, every group is thinned alike, keeping the
  proportions the sliders give them, and evenly over the whole lawn;
  none whose slider is above zero is left out. Whatever the lawn, the plants are held to the most bricks
  set by **Most plant bricks**, under **Most cells in one form**: it
  starts at what this computer gives them, a quarter of its memory at
  about 400 bytes a brick, half the graphics card's at about 64, and
  never more than 4 million (a browser page keeps 1 million), and takes
  any number you type, kept on this computer for the next run. Over what
  the computer gives, a line under it says planting may run out of
  memory, and nothing stops it. It is read at the next Randomize;
  `--most-plant-bricks` at launch sets it for that run. A note under
  **Randomize** says when a bound left plants out, how many and about
  how many bricks, and which bound. Press again for another landscape: the last one's
  plants are replaced, except any you have changed. One Ctrl + Z takes
  it all back. The plants appear as they are built, many at once behind
  the window. **Clear plants** beside it takes away every plant Randomize
  set on the landscape, those you have changed among them, and keeps those
  you added yourself; it is greyed where there are none, and Ctrl + Z puts
  them back. A plant keeps Randomize's mark through any change you make
  to it, which is how it is known, with where it stands from the
  landscape, which says which landscape it is of. A change of the
  landscape's settings that moves ground its plants stand on (**Floating
  island** on or off, **Sloped edge**, its steepness, **Curviness**,
  **Roughness**, the seed, **Grass coverage**), or a stroke of the brush or a
  touch's dot dragged that does, plants it again on the new ground
  from the same seed once you let go of the control or the mouse, as a new climate
  does: the plants Randomize set that you have not changed are replaced,
  the rest stay, and one Ctrl + Z takes back the change and the planting.
  A change that moves no ground under a plant, such as **Protrusion**,
  plants nothing again. **Another**
  beside the seed still changes the blades alone.
- The waterfall faces the view: the first press takes the way the camera
  looks, to the nearest 5 degrees, and every later press keeps it, so
  another landscape is composed for the same view. The toast says which
  way it faces. The densities and climate, which landscape was made last and the
  way it faces are saved with the lawn, and a lawn opened again goes on
  from them.
- **River width** (50% to 690%) and **Pond size** (50% to 1200%) make the rivers and
  streams wider and the ponds larger, 100% being the sizes they always
  had on the lawn a landscape starts at; on a larger landscape the river's
  base grows with it, as many times as it is larger across, and the ponds'
  by the square root of that (a landscape 1000 by 800, about five times
  larger across, has ponds about two and a quarter times as wide), so that
  water is a feature of a large landscape and not most of it; each press of
  Randomize draws its river and ponds two thirds to half again as wide
  about them. The edge's wobble and the river's winding grow with the
  landscape's size too. A river is 150% wide at the least, a stream
  of water five microbricks (a stud) across, so that its bed is whole
  plates: a narrower width asked for is set to 150%, and a line under the
  slider says what was asked and why. River width widens the streams that run from raised ponds at once,
  and Randomize's river (its level bed wider) at the next press.
  Randomize's river runs out of the waterfall's lower pond, the two one
  water, to the edge of the landscape and over it, where it falls down
  the bank to the foot (or down a wall, or off a floating island); where
  the pond is by the edge the river is short, but still water from the
  pond to the bank. It runs away from the fall, towards the view, and
  meanders on the way, as a river's sine-generated curve does: bends
  about twelve river widths long, fewer on a short river so that three or
  more fit, rounded all along and none tighter than about half the
  river's width, some deeper than others. A mere near it is joined to it by a channel. Pond size enlarges the
  ponds Randomize digs: the waterfall's lower pond, the tarns on their
  hills and the meres in the low ground, each wider and as deep as
  before. The pond on the waterfall's table stays as it was, so that the
  fall still has its lip. A new lawn starts at 150% each.
- **River depth** and **Pond depth**, 0 to 40 microbricks, are how deep
  rivers and streams, and ponds, are in their middles (a player is 25
  tall). A new lawn starts at 10 and 16; Randomize picks its own each
  press, a river 8 to 14 deep and a pond 12 to 22, and sets the sliders
  to them. Only the ground under the water moves: the surface and the
  shore stay where they were, a cell beside the shore is a cell deep, and
  the bank under the water goes down steeply to the depth, three cells in
  for a river and six for a pond (a pond too small for that is as deep as
  its banks reach). Narrow water is a river's: Randomize's river and the
  streams from raised ponds. 0 leaves the water as deep as the ground was
  dug. Neither is deeper than Max depth less where the water stands and
  two more (the soil over the ground): a deeper one is set to that, and a
  line under the sliders says what was asked and why. The landscape's
  edge comes down to the deepest bed, and the plants Randomize set stand
  again on the ground once the slider is let go. The
  beds and banks are whole plates at any depth.
- **Shore width**, 0 to 20 microbricks, 5 for a new lawn, is how far the
  sand reaches from ponds and streams. The sand rises gently from the
  water, about a third of a microbrick for each microbrick across, so a
  steep bank ends it sooner and a flat one lets it run the full width.
  At 0 there is no dry sand, only the wet margin. The
  it is whole studs, 0, 5, 10, 15 or 20: another width is set to the
  nearest, and a line under the slider says what was asked and why.
  Reeds keep to the water's edge, four microbricks out at the most,
  however wide the sand.
- **Leaves can be walked through in the game**, ticked for a new lawn,
  is one tick for every plant Randomize sets on the landscape, apart from
  each Plant form's own: their leaves, needles, petals and mushroom caps
  are written with collision off, and their trunks, stems (a mushroom's
  too) and stumps solid.
  Changing it changes the plants Randomize set that you have not changed
  since; a plant you have changed keeps its own tick.
- Where the edge slopes, Randomize sets the pond on the table a bank's
  width in from the outline, and lowers the table to fit on a small lawn.
  A lawn needs an outline 36 microbricks across for a waterfall at 50%,
  where 20 is enough with the edge unticked.
- The view draws water see-through, so the basin shows under it.

<img src="images/plant-landscape.png" width="420" alt="A lawn made a landscape by Randomize, with a waterfall, a river, trees and flowers"> <img src="images/plant-landscape-large.png" width="420" alt="A lawn 300 by 240 made a landscape: oaks, pines, birches and cherries round a table of rock with a fall">

<img src="images/plant-stream.png" width="420" alt="A lawn with a small pond in a hollow on a hill and a larger pond below it, joined by a narrow stream of water that steps down the slope in a sandy channel">

<img src="images/plant-waterfall.png" width="420" alt="A pond on a table of raised ground and a waterfall from a notch in its edge down a rock face to a pond below"> <img src="images/plant-cliffs.png" width="420" alt="Three hills of three heights: grass, bare soil, and rock in ledges">

<img src="images/plant-waterfall-frozen.png" width="420" alt="The same waterfall in the Winter colours: frosted grass, snow on the ledges of the rock, and the fall and both ponds ice">

<img src="images/plant-pond.png" width="420" alt="A lawn with a pond dug in it: blue water with a flat top, a rim of sand, and bulrushes standing round the margin">

The reeds round a lawn's water are small: stands of three to six blades a
microbrick wide that curve outwards, some with a brown head, after the
"Smaller Pond Reeds" prefab. (The picture above shows the bulrushes they
replaced.)

**Frozen pond** writes the water as ice: collision on, and less
see-through. Choosing the **Winter** climate ticks it and any other
climate unticks it. Neither it, the **Climate** of a lawn without
plants, nor what is walked through (the blades, a plant's leaves)
builds the landscape again: no brick depends on them, and the colours
and what the game's file says of each brick change at once. Each of grass's sets (one for each climate) has
sixteen colours (and the Mediterranean, Desert and Tropical sets are the
climates' grounds): the soil, three greens, the bed of a pond, water, sand
and stones, then the darker soil of a cliff, three greys of rock, the
ledges on the rock (snow in Winter), the white water under a fall, and
last a reed's leaf and the darker foot of it. Reeds are green by the water
in every climate, a desert's sand included; in the first five sets they
keep the blades' greens, as before.

**Blades can be walked through in the game** writes the blades with their
collision off, so a player walks through the grass and stands on the
soil. Untick it for solid blades. Grass that has been turned or flipped is
written solid.

### The ground: studded plates with tufts of grass

A landscape's ground is the game's studded plates on the stud grid, with
its ramps between their levels, and tufts of blades on the level grass as
thickly as **Grass coverage** says. (Until 2026-11-22 there were two
styles, **Blades**, microbricks under blades, and **Studded plates**; the
user merged them into this one.)

- **Plates.** The ground is cut into squares a stud across (5
  microbricks), on the landscape's own stud grid. Each square is one
  column of plates whose top is a whole number of plates up (2
  microbricks each), the height of the ground there taken down to the
  plate under it. The top plate is green, one of the three greens for
  each level, so that a terrace is one green and is laid in few bricks;
  under it is soil. Columns side by side join into the largest bricks
  they fill.
- **Ramps.** Where the ground steps down a plate or two, a ramp runs
  from the upper square over the terrace below: its studded flat is the
  upper square, and its slope covers the terrace to the next step. A
  wide terrace has a long, gentle ramp and a narrow one a short, steep
  one. At most four studs long and three plates tall; steeper ground
  stays a step of plates. Ramps side by side join into one wide ramp.
- **Corners.** Where two terraces meet in an inside corner, the game's
  inner corner ramp takes the place of the two ramps that would cross.
  The game has no outer corner ramp, so where a hill's corner leaves a
  square notch between two ramps' sides, a microbrick outer corner wedge
  fills it, sized to the two ramps and carrying both their slopes.
- **The foot of a ramp.** The game's ramp ends in a lip a microbrick
  tall, half a plate. A microbrick wedge a stud long and a microbrick
  tall on the plate below carries the slope down that last step, so a
  slope meets the plate under it with no step.
- **Rock.** A cliff of rock is grey plates in beds, under a ledge plate.
  Its faces are, by turns, grey ramps two or three studs long and several
  plates tall, some starting a plate under the top; microbrick wedges of
  rock a stud across leaning on the foot of the face; and plain steps.
  Bare soil is brown plates.
- **Water.** The ponds and streams are in plates too (the user,
  2026-11-20). A square more than half water is a column of plates for
  the bed, mud or sand on top, with water over it to a whole plate: the
  level most of its water stood at, taken down to a plate. A square of
  the shore is sand where more than half of it is sand, and otherwise
  grass, soil or rock, never lower than the water beside it, so the
  water is held in. Where a stream runs aslant and two squares of its
  water meet only at a corner, the square beside both with more water
  in it is water too, so the stream runs on unbroken. Rivers are 150%
  wide at the least (see **River width**).
- **Microbricks** remain only where plates cannot stand for the ground:
  the squares the landscape's outline cuts (they have no ground outside
  it), and the squares with falling water in them (a waterfall, the water
  round its foot, and a stream's steps of two microbricks or more), whose
  water reaches up to where it falls from and has no level top. A square
  of water beside such microbricks lower than its water is microbricks
  too. Grass laid in microbricks is two green microbricks over the soil,
  and the ramps' corners and feet are microbrick wedges.
- **Plants.** Plants, reeds and stones stand on the plates, and in water
  on the bed: Randomize and the brush work as they do in Blades, and the
  plates follow the ground they shape.
- **Floating island.** **Separation** pulls the underside's hanging
  points apart, each narrower with shallower rock between them, so that
  each reads on its own at a high Protrusion; **Points** is how many
  there are, 1 to 12 (0 lets the seed choose one to three). **Fall
  length** is how far a waterfall off the island's edge falls past its
  lowest rock before it is spray, 4 to 125 microbricks (25 to begin
  with). Randomize's river runs over its sill to the outline as wide as
  it is and falls off there; a walled landscape's falls down its wall to
  the foot, and a sloped one's runs across its sill and down the bank.
- **Tufts.** A tuft stands only on a level plate of grass, never on a
  ramp, sand or rock. **Blade length** and **Blades can be walked
  through** are shown only while Grass coverage is over 0.
- **Where it stands.** A landscape moves a stud across and a plate up at
  a time, so its plates line up with any studded brick laid beside it. A
  landscape standing off the studs, from a save or the MCP, says so at the
  top of its panel, and moving it puts it on them.

## Furniture

**Furniture** builds a piece of furniture from boards and boxes: a
bookcase, described first, and twenty-six other kinds, described under
[The other kinds](#the-other-kinds). A bookcase is laid out from its size and not
fitted to a shape, so it has no discrepancy at any size and is built at
once. How it is made is in [algorithm.md](algorithm.md), section 7.12.

<img src="images/furniture-bookcase.png" width="330" alt="A bookcase in bricks: an oak carcass with a cornice and a skirting, four openings, and books of several colours standing in runs, with a pile lying flat and one book leaning"> <img src="images/furniture-small.png" width="330" alt="A low black bookcase with two openings and books in bright colours: a gap on each shelf, and on the lower one a pile of books lying flat with a box on top">

A bookcase has a dot on each of its six sides, as a cube has, and a
**Width**, a **Depth** and a **Height** in whole microbricks. Dragging a
side or moving a slider builds it again: a taller bookcase gains shelves, a
wider one gains uprights, and the books are set out again on the shelves
that changed size. The width and depth sliders change it about its middle
and the height slider at its top, so it stays on the floor. Its front is on
the low Y side, and R (a quarter turn about the upright) faces it another way.

| Setting | What it does |
|---|---|
| **Board thickness** | How thick the sides, top, shelves and uprights are, 1 to 8 microbricks. Boards are made thinner on a small bookcase: no thicker than a twelfth of its width or height. |
| **Shelves** | How many shelves stand between the bottom and the top. At the left end of the slider, **by spacing**: as many as the height has room for. |
| **Shelf spacing** | The clear height wanted between one shelf and the next. The openings are equal to within a microbrick and as near this as the height allows. |
| **Uprights where it is wide**, **Widest bay** | Divides a bookcase that is wider inside than the widest bay into equal bays. |
| **Plinth height** | Lifts the bottom board off the floor on a recessed kick board. At 0 it stands on the floor. |
| **Back panel** | A panel one microbrick thick, in the second wood colour. |
| **Cornice and skirting** | A chamfered moulding under an overhanging top and another round the foot, made of sloped bricks. The carcass is set in by their depth, so the size is the size of the whole piece. |
| **Books** | How full the shelves are, from bare to packed. |
| **Seed**, **Another** | Which arrangement of books: any whole number, each a different one. |

Books stand in runs against the sides of each bay, with the room left over
in one place. Some shelves have a book leaning on the end of a run, a pile
lying flat, or an ornament. Each book is one brick, and a leaning one is
two or three. No book overlaps another, floats, or passes through a board.
A shelf keeps its books while the bookcase is resized, as long as the
shelf's own size does not change.

<img src="images/furniture-library.png" width="700" alt="A wall of bookcases in bricks, six bays wide and six openings tall: runs of books against the uprights with gaps between them, piles of books lying flat, leaning books and a few ornaments">

**Colours** offers four sets: oak with mixed spines, dark walnut with
leather, white with pastels, and black with brights. A bookcase is
coloured **As the pattern has it**. The first colour is the wood, the
second the back panel, and the other six are shared among the books, so
that no two books side by side have the same one. Change any of the eight
under [Colour](#colour) to make a set of your own.

A bookcase starts 36 microbricks wide, 10 deep and 60 tall, which is
87 bricks. A low shelf 20 wide and 20 tall is 27,
and a wall 400 wide and 240 tall is 3,877, laid in about 0.3
ms. A bookcase of more than 12,000 openings or 60,000 books is refused,
and the panel says what to change. Furniture is built in single
microbricks only, and **Mirror** does not apply to it. It can be turned,
flipped, moved and put on a grid of its own like any form, and it is joined
to another form by cutting alone.

### The other kinds

**Kind** lists every piece in groups. Each is laid out afresh at every
size, by the same dots and sliders as the bookcase, and each has two or
three settings of its own under its own names.

| Group | Kinds | Their own settings |
|---|---|---|
| Storage | bookcase, cupboard, chest of drawers | how many doors or drawers; knobs, bars or no handles; a plinth or feet; a drawer row. A low, long cupboard is a sideboard |
| Tables | dining table, coffee table, side table, desk | square, tapered, turned or round legs, a trestle or a pedestal; a rectangular or round top; stretchers, a shelf or a drawer; a desk's drawers. A coffee table's top is a pane of glass in a wooden frame, and its legs are round unless another leg is chosen |
| Seating | chair, bench, bar stool, sofa | a back of slats, a ladder, a panel or spindles; a cushion; arms; a bar stool's pedestal or four legs, and a low back; a sofa's seats (one is an armchair); square or rolled arms; legs or a skirt |
| Lights | lamp, chandelier, wall sconce, Tiffany lamp | a drum, cone or globe shade; a chandelier's design and arms; a Tiffany lamp's shade and glass; **Lights shine in the game**. A lamp 24 microbricks tall or more is a standard lamp, and a chandelier under 10 across or 8 tall a single shade on a rod |
| Beds | bed, four-poster bed | a bed's design: a panel, slatted or railed headboard, or a platform, upholstered, sleigh or metal-frame bed; one or two pillows; a footboard; a four-poster's design, posts and curtains |
| Pictures | framed painting, framed portrait | the subject; what the sitter wears; a mount |
| Stairs | staircase | straight, dog-leg, L-shaped or spiral; the riser; balusters, a hand rail and newels |

<img src="images/furniture-tables.png" width="700" alt="Dining tables, coffee tables with a pane of glass in a wooden frame, side tables and desks, in three rows: each row one seed, so the pieces of a row share their legs, weight and colours">

<img src="images/furniture-seating.png" width="700" alt="Chairs with and without arms, benches with backs, armchairs (a sofa with one seat) and sofas, in three rows, one seed to a row">

<img src="images/furniture-storage.png" width="700" alt="Tall cupboards, low long cupboards with a row of drawers, and chests of drawers, in three rows, one seed to a row"> <img src="images/furniture-lights.png" width="700" alt="Table lamps with drum, cone and globe shades, two standard lamps, chandeliers with two, four and eight lights, a small chandelier that is a single shade, and wall sconces">

A number a setting leaves at the left end of its slider, **by its size**,
is worked out from the piece's size:

| Kind | Number | By its size |
|---|---|---|
| Desk, chest of drawers | drawers | one for every 6 microbricks of height |
| Cupboard | doors side by side | one for every 14 microbricks of width |
| Sofa | seats, each with a back cushion | one for each stretch as wide as the seat is deep |

**Chandeliers** come in four designs, and their arms, lights and detail
grow with their size. A Georgian has a stem of glass vases and balls
with arms in one to three tiers, drops under each candle from 24
microbricks across and festoons of beads from 28; a Maria Theresa has no
stem, a frame of bands strung with beads between a crown ring and an arm
ring, and a bag of strings under it; a Basket has candles on a hoop, a
tent of bead strings above and a bag below; a Gasolier has brass arms to
bulbs in glass tulips. A chain replaces the rod from 40 across. The
glass is the game's glass, and a player walks through it, since a
chandelier hangs at head height. With **Lights shine in the game** a
chandelier carries 8 lights under 40 microbricks across, 16 under 80 and
24 from 80, spread evenly over its flames; the other flames glow.

A **bed**'s **Design** is a classic bed with a panel, slatted or railed
headboard, or one of four modern beds: Platform (a low wide base on a
plinth set back out of sight, the mattress set in so the base shows round
it, and a plain board behind), Upholstered (a padded base on short legs
and a tall padded headboard in upright channels), Sleigh (a head and a
lower foot that curve out in ramps as they rise, on solid sides) or Metal
frame (thin posts, rails and spindles, in the game's metal). The seed
picks among all seven, and a four-poster's among all five.

A **four-poster bed** is the plain bed between four posts with a tester
over it: Elizabethan (a wooden tester with coffers, a panelled headboard
to the top, and foot posts with a carved bulb), Full tester (rails and a
swagged valance), Half tester (a canopy over the head only, with no foot
posts), Canopy (arched rails and swags) or Modern (thin square posts and a
plain frame of rails, with no valance). **Posts** are turned, reeded
from 8 microbricks thick, or square. **Curtains** hang in panels about
12 microbricks wide side by side along each side, each gathered by its
own tie and flaring to the floor, with a headcloth; the valance's swags
are as long as a panel. Where an even number of panels hang across an
odd width at the foot, the middle two part by a microbrick, so that the
bed is its own mirror image. The curtains and valance can be walked through
in the game; the blanket, pillows and woodwork are solid. A longer bed has more panels and more swags, not
wider ones, and a wider bed more pillows: as many as fit at 12
microbricks and a gap of one (the plain bed's **Pillows** at "As its
width has it" goes by the same rule, so a bed 26 to 28 wide now has one,
and from 29 two).

A **Tiffany lamp** has a shade of glass pieces, each edged in metal foil,
on a bronze base with a bulb inside. The shade is a cone, a dome, or a
dome whose lower edge droops in lobes. The glass is rows of pieces, a
band of dragonflies round its lower part, or wisteria hanging from leaves.
The shade's curve is laid in ramps and corner pieces that follow the cone
or dome, so its outline is smooth rather than stepped. Its rim is a bronze band whose
corners are the game's rounded microbricks; the stem and the finial over
the crown are poles, and the foot is round slabs, each narrower than the
one under it. The glass is bright stained glass of many hues, each set its
own (ruby, cobalt, emerald and amber; greens to amber with a red band;
blues and teal under amber dragonflies; leaf greens and sky under
lavender wisteria), in pieces about two fifths of the shade across (5 to 9
microbricks), each edged by one microbrick of foil on two sides and none
beside the bronze. The glass colours start at an alpha of 102, the game's
glass at intensity 6, which the editor draws about two fifths solid, so
the bulb and the far side show through; they are written as the game's
glass, and a lamp starts in its glass's set of colours. Whether the bulb
lights a room through the glass in the game has not been tried. A shade
built of grids at other angles (pass 2) is not done yet.

A **staircase** climbs its box: straight along its depth, a dog-leg of two
flights side by side with a half landing, an L of two flights with a
quarter landing, or a spiral round a central post. Each step is
**Riser** high, 2 microbricks unless set; the step a player can climb has
not been measured in the game. A spiral turns as far as its height and
riser take it. With **Balusters and a hand rail** the rail stays inside
the box, so the stair climbs 12 microbricks less than the box is tall.

A few ticks change more than their name says. A bench given **A back**
takes its height to the top of the back, with the seat a little under half
way up. A bench's **Seat** says whether it has cushions; **Cushion
width** says how wide each is (32 microbricks unless set). As many whole
cushions as fit lie along the seat with a seam of one microbrick between
them, centred, so stretching a bench adds cushions: one at the usual 34
long, two at 68, three at 102. **Bevelled cushions** slopes the top edge
of each all round with ramps and corner pieces. A bench's back has no loose cushions, so the width and bevel are the
seat's alone: a panel back on a cushioned bench is upholstered as one
board between the posts. A desk without **Drawers at both ends** has drawers at one end and
two legs at the other. Some seeds give a dining table stretchers whether
or not they are ticked. A round top on a table as wide as it is deep is a
round slab, and on a longer table an octagon, its corners cut at 45
degrees; the legs stand in under either.

### Studded bricks and ramps

The game's studded brick and plate (`PB_DefaultBrick`), its ramp
(`PB_DefaultRamp`) and the ramp's inner corner
(`PB_DefaultRampInnerCorner`) are pasted, placed from the bar, resized,
drawn and written back to the game as themselves (the user, 2026-11-20).
A stud is 5 microbricks across and a plate 2 tall, and all three are
resized by whole studs across and whole plates up.

- **The studded brick** is a box. Its top carries a stud for every stud
  across it and its underside an inlet for each, drawn as the game's
  decals are and not built as geometry.
- **The ramp** is flat for one stud at its high end, then slopes down to
  a lip a microbrick tall at its low end. Made longer, the flat stays a
  stud deep and the slope takes the rest, so a longer ramp is gentler;
  made taller, it is steeper. Its flat carries studs, its whole underside
  inlets, and its slope the game's speckle: a fine grain of tiny light
  and dark specks, like sand-blasted plastic.
- **The inner corner** is two ramps at right angles: flat in an L a stud
  wide along two sides, studded, and in the quarter between them a speckled
  valley falling to the lip at the far corner.

The user's two examples, a landscape of 99 studded plates and the two
ramps, paste with nothing left out and copy back the same in every
respect.

### Poles, round and octagonal bricks

Where a part of a piece is round, it is laid as one of the game's round
bricks. These bricks are drawn in
the editor as they look in the game, written to the prefab under their own
names, and pasted back.

| Brick | In the game | Size | Used for |
|---|---|---|---|
| Pole | `PB_DefaultPole` | any length, any size across | round legs; a pedestal's column; a lamp's stem; a round slab no fixed brick fits |
| Round brick and plate | `B_1x1_Round`, `B_1x1F_Round`, `B_2x2_Round`, `B_2x2F_Round` | 5 or 10 across, 6 tall or a plate 2 tall | a round seat, foot or top of exactly that size |
| Square plate, round plate, thin lattice | `BP_SquarePlate`, `BP_RoundPlate`, `BP_LatticeThin` | across both ways, a stud at a time; 2 thick, the lattice 1 | placed by hand and pasted; no piece lays them |
| Octagonal bricks | `B_1x_Octo`, `B_2x_Octo`, `B_1x1F_Octo`, the elbows `B_1x_Octo_90Deg` and `B_2x_Octo_90Deg`, the T pieces `B_1x_Octo_T` and `B_2x_Octo_T`, and `B_2x2F_Octo_Converter_Inv` | 5 or 10 each way, plates 2 tall | drawn and written; no piece lays them yet |
| Rounded microbricks | `PB_DefaultMicroRoundHalf`, `PB_DefaultMicroRoundCorner` | any | the corners of a bar stool's foot ring |

The round and octagonal bricks other than the pole cannot be resized: the
game makes them at one size each. A round brick stands on a narrower band
at its foot, and a round plate has a smaller raised disc on its top, as in
the game. The editor draws both so (2026-11-18), in the proportions of the
LDraw library's parts for them (see [algorithm.md](algorithm.md)). The
ends of the round bricks and plates, 1x1 and 2x2, carry the game's stud
marks, one to a stud across, cut off by the round edge as in the game: a raised square
stud on top (on a round plate, on its lip) and a dark square inlet
underneath. They are drawn by the editor alone, turn with the brick, and
change nothing that is copied to the game. Of the other bricks only the
studded bricks have them (see [Studded bricks and ramps](#studded-bricks-and-ramps)):
poles and microbricks have none. Bricks seen through,
less than opaque, are drawn as plain tinted glass without them.

The round and square dining plates and the thin lattice are drawn in
their true shapes (2026-11-18), measured from the user's screenshots: each
dining plate a dish with a flat rim, a sunken floor and a sloped underside
on a foot, and the lattice a diamond ring to a stud. They are resized as
the game composes them from parts: a dining plate keeps a stud's corners
and stretches between them, so a round one at 2x4 is a rounded
rectangle, and the lattice repeats its ring (see
[algorithm.md](algorithm.md)). The pole and the two rounded
microbricks can be any size, and a pole may be wider one way than the
other.

They appear in these pieces:

- **Coffee table:** its legs are poles, unless **Legs** chooses another leg.
- **Dining, coffee and side tables:** **Legs** offers **Round**, poles as thick as a square leg would be. A pedestal's column is a pole, and under a table as wide as it is deep its foot is a round slab. A round top on a table as wide as it is deep is a round slab.
- **Bar stool:** the seat is a round slab, a 2x2 round plate at the usual size of 10 across; a collar under it, the column and the foot are poles. The foot ring is four bars with a rounded microbrick at each corner.
- **Lamp:** the stem is a pole, and the base and a jar on the stem are round slabs where they are as wide as they are deep.

Where both a fixed round brick and a pole would make a part, the part
says which. A post, leg or stem is always a pole, of any length, so that
a post is the same brick all along. A seat, foot or top is the fixed
round brick or plate where its size is exactly one of theirs, and a pole
otherwise. This rule is a default, kept in one place in the code
(`special::round_for`) until the question is settled.

A blend or stripes leave each of these bricks whole, in the colour at its
middle. A join treats one as the box it stands in: where another form
cuts into that box, the brick is cut into microbricks. The brick count
in the panel says how many there are.

**Seed** picks every choice a setting leaves on **Random**: the legs,
the back, the handles, how heavy the sections are, wood or a thin metal
frame, panelled or flat fronts, a cornice. **Another** takes the next
seed. The seed picks the same way for every kind, so pieces of one seed
are a set, in the same wood and of the same weight. A metal frame is
always thin and plain: square legs, no planks, no cornice. A leg is turned or tapered only where it is thick enough to be (three
microbricks and two), so beside a table with turned legs a chair at its
usual size, whose legs are one microbrick, has square ones. Changing a piece's kind keeps its
seed. **Make all the furniture match this** gives every other piece in
the workspace this one's seed and colours in one step. Bookcases are left
as they are.

<img src="images/furniture-set.png" width="700" alt="One seed's set: a dining table, two chairs, a bench, a low cupboard, a standard lamp, a coffee table with a glass top and a sofa, all in one set of colours">

**Colours** offers fifteen sets, and the seed picks the one a piece
starts in, so pieces of one seed start in the same set. They are colours
for what things are made of: the wood, a second wood or the paint of
doors, metal, upholstery, a second cloth, the light of a lamp, pale
linen, and a top of another stuff. One set therefore paints every piece
of a room.

A lamp's shade is a drum (a straight-sided ring round the light), a cone
that slopes in towards its top, or a globe that is light all through.
A lamp's bulb or flame is written to the game as a glowing brick, and
with **Lights shine in the game** ticked it also carries a real light: one
to a lamp and one to each candle, eight at most. Handles, a lamp's stem
and a metal frame are written in the game's metal.

A picture hangs flat against the back of its box. A painting is a sunset
over water, a landscape of hills with firs (on some seeds, mountains or a
lake), or an abstract of rectangles, bands or arcs. A portrait is a cartoon head
and shoulders whose skin, hair, clothes and smile the seed picks. Each
subject has its own sets of colours (a warm sunset and a cool dawn;
summer, autumn and winter). A picture is drawn a microbrick to a pixel,
so a larger frame holds a finer picture. A face reads from about 18
microbricks of picture width, and below that it is a head with two eyes
and a mouth.

<img src="images/furniture-portraits.png" width="700" alt="Ten framed cartoon portraits in two rows, each a different smiling sitter"> <img src="images/furniture-paintings.png" width="700" alt="Twelve framed paintings in three rows: sunsets over water, landscapes of hills and firs, and abstracts">

Every kind but the three with fitted plants has no discrepancy. A dining
table is 8 to 37 bricks, a chair 9 to 16, a cupboard
10 to 28 and a sofa 10 to 16, depending on the seed, and each
is laid in under a hundredth of a millisecond.

## Mazes

<img src="images/maze-theta.png" width="340" alt="A theta maze of six rings seen from above, with its way through marked by a yellow strip"> <img src="images/maze-hedge.png" width="340" alt="A theta maze with walls of clipped hedge on a brown floor">

**Maze** builds a maze to walk through. It has one way in, on its rim,
and a room in the middle. Every part of it can be reached, there are no
loops, and there is exactly one way from the way in to the room. How it
is made is in [algorithm.md](algorithm.md), section 7.11.

| Setting | What it does |
|---|---|
| **Kind** | **Theta** is rings of corridors about a round room, with walls that are arcs and spokes. **Grid** is square cells about a square room. |
| **Rings** | How many rings, the room counted as the first, from 2 to 40. Changing it keeps the corridors' width, so the maze grows. A grid maze has this many cells from its middle to its edge. |
| **Ring gap** | A corridor and one wall, in microbricks. Changing it keeps the rings and resizes the maze. A corridor is at least 3 between its walls. |
| **Cells in the first ring** | How many cells spokes cut the first ring into, 1 to 64 (theta only). Fewer are used if that many would leave no room to pass between the spokes. |
| **Cells double** | How the number of cells grows outwards (theta only): **to keep cells square**, or every 1 to 8 rings. To keep cells square, a ring has twice the cells of the ring inside it wherever its cells would otherwise be more than twice as wide as the corridor. The number only ever doubles, so every spoke lines up with a spoke of the ring outside it. Every 2 is what the older brickmaze tool did. |
| **Wall thickness** | Whole microbricks. A maze starts 5 thick, with six rings 24 apart. |
| **Wall height** | How tall the walls stand above the floor. |
| **Way in, round the rim** | Where the gap in the rim is, in degrees round from the X axis. |
| **Floor thickness** | A floor under the whole maze, or 0 for none. |
| **Mark the way through** | Lays a strip one microbrick high along the ground from the way in to the room, in its own colour. Untick it before copying a maze that someone is to solve. |
| **Stepping-stone footpath** | Hedge mazes only. Lays separate stepping stones along the corridors between the hedges, about five microbricks across with gaps of three, one flat layer a microbrick thick in the layer the hedges stand in, on the floor if there is one. Between the stones is the floor, or nothing. They keep three microbricks or more from the hedges' foot and from under any leaning tuft, and run through every corridor, the room and the way in. With the way through marked, the stones keep their own colours and the strip is laid on the ground in the gaps between them, a microbrick high, under no stone and no hedge, so the way reads as one line broken only by the stones. |
| **Seed**, **Another** | Which maze. The same seed and settings are always the same maze. |

Two dots size it in the view. The dot on the rim drags the radius, which
widens or narrows every corridor and keeps the rings. The dot over the
middle drags the walls' height. Ctrl + scroll resizes it too.

**Texture** sets what the walls are made of:

| Texture | The walls |
|---|---|
| **none** | plain fitted walls: long sloped bricks round every ring, a few hundred to a few thousand bricks |
| **hedge** | the Plant form's hedge grown along every wall, with its **Density**, **Looseness**, **Berries** and seed. At least 6 thick and 12 tall; walls under 10 thick are made 10 when hedge is chosen. |
| **bricks** | courses of straight bricks that run level along each wall and round the rings with it |
| **cobblestone** | straight-sided stones, laid round the rings as the bricks are |
| **planks**, **medallions** | the same patterns as on a floor, wrapped along each wall |

<img src="images/maze-bricks.png" width="340" alt="A theta maze with brick walls: level courses of red brick round every ring wall"> <img src="images/maze-grid.png" width="340" alt="A grid maze seen from above with its way through marked">

In bricks or cobblestone, a theta maze's walls are built as a builder
builds a curved wall, of straight pieces only: each ring wall is cut into
straight segments, each on a grid of its own turned to the wall there,
and laid in cubes, with no ramp on the curve (see
[Curved walls](#curved-walls)). Each spoke is one segment on a grid
turned to its own angle. A ring wall's segments end where spokes meet it,
so a spoke meets a corner of the ring wall. Planks and medallions colour
the walls and never move them: on the curved face of a ring wall each
long sloped brick is one colour to a course. A grid maze's walls are
square to its grid and carry any pattern exactly. Rug and stepping stones
are not offered for a maze.

Choosing a texture brings its colours, as it does on every form. With
plain walls there are three colours: the floor, the walls, and the strip
that marks the way through. With a texture there are eight: the first is
the floor and the mortar, and the last is the strip. A hedge maze has
sixteen: the same eight, with the stems first, and eight for the
footpath's stones. A hedge maze saved with eight colours gives its path's
stones the hedge's colours until the footpath is ticked in the panel,
which adds the stones' own.

A hedge maze and a textured maze are tens of thousands of bricks. A maze
is refused, with what to change, if its corridors would be under 3
microbricks wide, its walls over 40,000 microbricks long in all, or its
hedge more than can be built in a few seconds. It can be turned,
flipped, moved and put on a grid of its own. It cannot be mirrored.

## Pillars

**Pillar** builds a column of one of the classical orders, or of their
kin, from its foot to the top of its capital, with a pedestal under it
and an entablature over it if asked for. Its parts are told apart by
colour, in a white marble to start with (sandstone and granite are among
its sets of colours). How it is laid out is in
[algorithm.md](algorithm.md), section 7.16.

| Order | What it is |
|---|---|
| **Pier** | A plain post, round or square, with a chamfered foot and cap. |
| **Tuscan** | A plain shaft narrowed by a quarter towards the top, on a plinth and a torus, under a round echinus and a square abacus. 7 diameters tall. |
| **Doric** | Greek Doric: no base, a fluted shaft with sharp edges between its flutes, rings under a flaring echinus, a square abacus. 7 diameters tall, or 8 on a **Base** (Roman Doric). |
| **Ionic** | A fluted shaft on an Attic base (two tori with a hollow between), under two scrolls whose spirals face front and back. 9 diameters tall. |
| **Corinthian** | A fluted shaft on an Attic base, under a capital as tall as the column is thick: a bell with two rows of eight leaves, a small scroll under each corner of the abacus, and an abacus with hollow sides. 10 diameters tall. **Composite** puts Ionic scrolls on the corners over the leaves. |
| **Clustered pier** | Gothic: four or eight slender shafts round a core, untapered, with base and capital following their plan. |
| **Cushion** | Romanesque: a plain shaft under a cube rounded off underneath to meet it, each face a half disc. |

| Setting | What it does |
|---|---|
| **Radius** | Half the column's lower diameter. A pillar starts 24 across. |
| **Its order's own height**, **Column height** | The column's height from the foot of its base to the top of its capital: its order's own number of diameters, or a height of your own. The dot at the top of the capital sets it too. |
| **Square (a pilaster)** | A square shaft with flat faces and the capital and base swept round a square: pier, Tuscan, Doric, Ionic and Corinthian. |
| **Fluted** | Flutes down a Doric, Ionic or Corinthian shaft, each running straight from the bottom of the shaft to the top. A fluted shaft does not narrow along its flutes: at brick scale the narrowing could only be steps, which broke the flutes into bands that did not line up. It narrows in a short hollow curve above them, under the capital. |
| **Pedestal** | A pedestal under the column, a third of its height. |
| **Entablature** | A beam over the column a quarter of its height: architrave, frieze and cornice. Ionic and Corinthian architraves have three steps (fasciae), a Doric frieze has triglyphs, and from 32 across the cornice has dentils. Over a row of pillars it is one beam across them all. |
| **Pillars in a row**, **Spacing (diameters)** | A colonnade: up to 16 pillars along X, the row's middle at the form's point, the clear space between neighbours in lower diameters. 2.25 is the spacing Vitruvius thought best. |

Detail grows with size. Under 6 across every order is a pier. Ionic and
Corinthian capitals need 12, and below that are built as Tuscan; a
clustered pier needs 12. Flutes start at 16: up to 31 across a
shaft has fewer, wider flutes, as many as keep them 4 microbricks apart,
and from 32 the full 20 (Doric) or 24. An order the pillar is too thin
for is greyed in the **Order** list, saying how wide it needs to be. A
pillar made thinner than its order needs has its order set to the one it
is built as, and a line in the panel says why until its width or its
order is changed again; widened, the order can be chosen again.

Every round part is laid as stacked rings of whole cells, the same at
every height of a ring: a shaft is one straight piece from its base to the
fillet under its capital, with no taper, and a moulding too small for a
cell at the pillar's width is left out rather than drawn as single cells.

## Meshes from files

<img src="images/mesh/editor.png" width="700" alt="The editor with a figure built from a mesh file: a head with brown hair, a red shirt, blue trousers, standing on a green disc, with the Imported form's settings in the panel">

**Imported** builds a 3D model made in another program. Drop the file on
the window, or copy it in a file manager and press Ctrl+V in the editor.
Either works whichever form is being edited: the mesh is added to the
workspace as a new form, and its settings are then in the panel like any
other form's. Imported is not in the Form menu, since a mesh form is made
by opening a file. How the bricks are chosen is in
[algorithm.md](algorithm.md), section 7.13.

Three kinds of file are read. What is read of each is its triangles and
its colours, and nothing else.

| File | Colours read from |
|---|---|
| Binary glTF (`.glb`) | its points' colours, its materials' base colours, and a PNG picture kept inside the file |
| Wavefront OBJ (`.obj`) | a colour written after each point (`v x y z r g b`) |
| PLY (`.ply`), text or little-endian binary | each vertex's `red`, `green` and `blue` |

A `.glb` file's JPEG or WebP picture is not read, and nor are an OBJ
file's separate material and picture files. The mesh then has its
points' colours, or none, and is coloured as any other form is. A file
may be up to 400 MB and 2 million triangles. A file that is damaged, or
that uses something not read (Draco or meshopt compression, a `.gltf`
with its data in other files), is refused with the reason, shown in red
where a form's problem is shown.

The file is copied into `Documents/brickloft/imports` under a name made
from its content. A saved form names that copy, so a save still opens
after the original file has been moved or deleted. A save opened on a
computer that has not the copy opens empty and says which file is
missing. Opening the same file there again brings the form back.

| Setting | What it does | What it costs |
|---|---|---|
| **Size (longest side)** | The length of the model's longest side in microbricks. The light blue dot sets it by dragging, and Ctrl + scroll changes it too. The model stays standing on its foot. | Twice the size is about four times the bricks and the time, and eight times the memory. The bricks follow the surface more closely, since they are the same size on a larger model. |
| **Up in the file** | Which of the file's axes points up. It is guessed when the file is opened: Z for a mesh that looks made by a network from a picture, else the axis the mesh has a flat underside along, else Y for `.glb` and `.obj` files and Z for `.ply`. | Changing it reads the file again. |
| **Generation Type** | **Smoothed** lays ramps and corner pieces in the model's faces, stretched to the whole-number slope nearest each face. **Blocks** uses cubes alone. **Regions** is Smoothed with each flat face that has noise on it found whole and laid as one plane on the grid, moved up to half a microbrick. | On the figure 100 tall, Smoothed is 4,462 bricks at 1.8% discrepancy and Blocks is 1,355 at 4.2% with four times the area of steps. Blocks is two to four times as fast. On a house with a rough roof, Regions is a quarter to a half of Smoothed's bricks, at 0.2 to 1.4 points more discrepancy; on the meshes a network made that were tried, it finds next to nothing flat enough and changes little (see [the algorithm](algorithm.md#713-meshes-made-by-other-programs)). |
| **Fill the inside** | Ticked, the inside is brick, in boxes as large as the game allows (4,000 microbricks along each side). Unticked, it is empty behind a wall of the **Shell thickness**, measured inwards from the cells the surface passes through. The wall is never thinner than that, up to 1.7 times as thick along a diagonal, and stepped on its inner face. | The inside costs few bricks either way. |
| **Drop loose pieces under** | Leaves out every piece of the build smaller than this that touches no other piece, or that hangs on the rest by a neck two microbricks through or less: the scraps that float round a model made from a photograph. Such a model starts at 12, any other at 0. | The largest piece always stays, and so does a part that is thin all along, such as a chair's leg. A lump on a thicker neck stays too. |
| **Smooth the surface** | How many times over the model's surface is smoothed before bricks are fitted, which takes small bumps off it and rounds its corners a little. 0 to begin with. | On a cottage made by a network, 40 times over was 4% fewer bricks and 8% less step, a little further from the file's surface. Changing it reads the file again. |
| **Colours** | How many colours the model's own are reduced to, up to 32. 0 leaves them out. A single brick of one colour among bricks of another is given its neighbours' colour. | More colours are more bricks, since a brick is one colour: the figure is 3,264 bricks in 4 colours and 3,940 in 32. |

A stretched piece is laid only where it stands no further from the model
than the single pieces it replaces. The brick size applies as it does to
every form: a model is fitted in single
microbricks, and in larger bricks only when it would need more cells than
**Most cells in one form** allows (see [Brick size](#brick-size)).
Bricks of 2 are about a quarter as many as bricks of 1 and twice as
coarse, so thin parts of the model are lost first.

The model's colours are listed under **Colour**, where each can be
changed, and choosing another colouring there (one colour, a blend,
stripes) paints the model that way in place of its own colours.

A mesh need not be closed. A hole in it is covered by a smooth skin, and
a model with no underside is closed off across its open edge. A closed
sheet thinner than a microbrick, such as a cloak or a leaf, is built one
microbrick thick. A sheet with one side only is not built.

A model can be moved, turned by quarter turns, flipped, put on a grid of
its own and joined to other forms. It cannot be mirrored. A model that takes more than a twentieth of a second to
fit is fitted behind the window, which goes on drawing the bricks it has
and says **Fitting the change...** until the new ones are ready.

<img src="images/mesh/house.png" width="340" alt="A house built from a mesh at the size its faces fall on the lattice: ten bricks, its roof two slopes of long ramps"> <img src="images/mesh/gem.png" width="340" alt="A cut gem of eight sloping faces built exactly, each face made of stretched corner pieces">

A model drawn in whole units and built at a size equal to its length in
those units comes out exact where its faces are flat. The house above
is 10 bricks and the gem 133, with no discrepancy.

## Colour

Each form has its own colouring.

| Colouring | What it does | Colours |
|---|---|---|
| **One colour** | the whole form in one colour | 1 |
| **Blend** | a gradual change from the first colour to the last along a chosen axis | up to 4 |
| **Stripes** | bands of each colour in turn along a chosen axis | up to 4 |
| **As the pattern has it** | each brick the colour its pattern gives it (see [The colours of a pattern](#the-colours-of-a-pattern)), or the colour a model from a file has there (see [Meshes from files](#meshes-from-files)) | up to 8 for a pattern, up to 32 for a model |

Click a colour to change it. **+** adds a colour and **-** takes the last
one away. Right-click a colour and choose **Copy colour**, then right-click
another and choose **Paste colour**, to make the two the same. The copied
colour is kept inside the editor, so a form copied with Ctrl+C stays on the
clipboard. The colour of picked bricks, and of the next brick to place, has
the same menu; pasting onto picked bricks colours them all, as one step to
undo. The colour wheel's own **click to copy** puts the colour's value on
the system's clipboard as text, to paste into another program (on Windows
and in a browser).

Beside every colour is the **eyedropper**, a small pipette. Click it, then
click a brick in the view, and the colour becomes that brick's colour as
it is drawn (a form's colour where it was clicked, or a placed brick's
own). The pointer is a cross while it waits; Escape, or the pipette again,
lets go without changing anything, and a click on nothing says so and
keeps waiting.

Each brick is one colour. For a blend or stripes, a brick that runs along
the chosen axis is cut wherever the colour changes, so the blend shows on a
form of any size: a cube 20 microbricks tall blended through three colours
changes colour every few microbricks up it, where it would otherwise be one
brick of one colour. The cuts add bricks. A sloped brick whose slope runs
along the axis cannot be cut into the same shape, and keeps one colour.

### Transparency

The colour wheel sets each colour's alpha as well as its hue, from 255,
opaque, to 0, wholly clear. A brick in the game has no alpha of its own.
Its colour is red, green and blue, and only its material makes it
see-through, so a brick whose colour has an alpha under 255 is written to
the game in its Glass material. The material's intensity runs from 0
(opaque) to 10 (clear), and the alpha is rounded to the nearest of these
eleven steps: an alpha of 128 is 5, and 51 is 8. Alphas from 243 to 254
round to 0, glass that is not seen through. Such a brick is still glass
and has the glass's shine, so an alpha just under 255 still changes how
it looks. At 255 a brick is plastic, or whatever its kind is written as
(a pond's water, a lamp's glow). Water or a lamp given an alpha is glass
at the alpha's intensity, and still lets the player walk through it or
still carries its light.

A blend fades the alpha along with the hue, so a form can run from solid
to clear, and a brick is cut where only the alpha changes. Stripes and a
pattern give each brick one of the colours, with that colour's own alpha.
A glazed form's panes are the exception: their alpha is the step its
glass's **Transparency** gives, whatever their colour's own, so one
slider sets a whole window.

The editor draws a brick of alpha under 255 seen through, at the game's
step for it, so a brick of alpha 250 looks nearly solid and one of 0
faint. Such a brick casts no shadow, and a click on it takes hold of its
form. A pond's water is drawn seen through whatever its alpha, because
the game's water is glass whatever its colour.

A save keeps a colour's alpha as a fourth number only when it is under
255, so a save whose colours are all opaque reads as it did before
colours had an alpha. Over MCP a colour is `#rrggbb`, or `#rrggbbaa` with
an alpha (see [mcp.md](mcp.md)).

## Fit and brick count

Every form is fitted as closely as its bricks can follow it, whatever that
costs in bricks (see [algorithm.md](algorithm.md#9-closest-fit)). The
panel once had a **Detail** section whose **Simplify**, **Brick size**,
**Brick budget** and **Use ramps and corner pieces** traded closeness for
fewer bricks.
The user removed it on 2026-11-21: "Do not sacrifice geometric fidelity
for sake of lower brick count. It's unnecessary. Brickadia and our own
renderer already implement optimizations to make it so."

Within that fit, alike neighbouring cells are joined into as few bricks
as fill the same room: each brick as long as the game allows, 4,000
microbricks (800 studs) along any side, which every microbrick shape
takes. Joining changes the brick count and never the shape, cell for cell
and piece for piece of every slope. Every fitted form is joined so as its
last step, whichever fitter laid it; placed bricks and a landscape's are
not (a landscape is laid tile by tile, so a touch of the brush lays only
the tiles it reaches). A **Longest brick** setting (80 by
default) held bricks shorter until the user removed it on 2026-11-21. A
save that still carries it is refused, the setting named as one that no
longer exists, as is a save with any setting removed before it (Brick
size, Brick budget, Simplify, Use ramps and corner pieces); over MCP,
`max_ext` and the others are refused the same way. One sloped piece of
an outline, a pyramid or a mesh may also reach as far as the game
allows, where it was held to 80 microbricks: a gentle slope is laid as
long ramps that follow it, closer to the form than the steps it was
(see [algorithm.md](algorithm.md#brick-length)).

Two settings at the top of the panel, under **Reset this form**, set
the limits every form is built within:

| Setting | What it does |
|---|---|
| **Sliders go up to** | how far every size slider reaches (radius, height, thickness, depth), from 20 to 25,000 microbricks, 1000 by default. Lower it for a finer slider. The dots drag as far, up to 12,500 from the middle. 25,000 is the largest any form may be across; a fixed ceiling keeps every length well inside the game's whole-number positions and every table sized by a length finite. A form within it may still be refused as too many cells: an oak 2000 tall builds in coarser bricks, and one 20,000 tall is refused. |
| **Most cells in one form** | the most cells one form may take up at its brick size, 32,000,000 by default. Type any number, or drag. A form over it at single microbricks is built in larger bricks (below), and is refused only when it is over even at the largest brick size it may be built in. Each cell can take 3 bytes while the form is built, so a higher limit can use a lot of memory and time: 32,000,000 cells held about 90 MB. A limit past what the computer will give is refused before the build begins, with the memory it would need. The setting is kept on this computer, in the same file as **Tooltips**, and never in a save. |

The panel shows the brick count by kind, the **discrepancy** and how long
the fit took.

### Brick size

Every form is built in single microbricks unless that is refused, because
at 1 microbrick it would span more cells than **Most cells in one form**
or need more memory than the computer gives. It is then built in the
finest larger bricks that are not refused, of 2, 3, 4, 6 or 8
microbricks, and a line under the brick count says so and why, for
example "Built in bricks of 6 microbricks: at 1 microbrick it would need
more cells than Most cells in one form allows (32,000,000). Raise that,
or make the form smaller, for finer bricks." MCP's `get_workspace` gives
the same line as `size_set_because`. A size is refused before any
fitting at it begins, so each size passed over costs next to nothing.

A form steps up only as far as it stays the form asked for. A wall or a
band stays at least two bricks thick, since at one brick it straddles
the bricks and half fills each; a filled sphere keeps four bricks to its
radius, and a flat form's depth stays a whole number of bricks. A form
too large even at that size is refused (below). A plant may step up to
8 microbricks, because a plant too large for single microbricks has
parts thick enough for larger ones, and its **Height** slider would
otherwise stop short. A maze and an arch built as hedge step up only
when they would be more hedge than may be built. Furniture, a pillar and
glass are built in single microbricks only.

### When a form cannot be built

A form that cannot be built keeps its last bricks on screen. The panel
says why in red, under **Reset this form** and again under the brick
count, and a window over the view says what failed, why, and what to do.
For a form over **Most cells in one form** even in the largest bricks it
may be built of, it gives the numbers, for example "Even in the largest
bricks it may be built of, the oak would need 247,482,752 cells; the most
allowed in one form is 32,000,000.", and has a button that goes to the
setting.

The window is shown once the change has settled: not while a slider or a
dot is being dragged, and not while the change is still being built. It
is not shown again for the same failure, and is shown again when the
failure changes. A build stopped with **Cancel** is not a failure and
shows nothing. Before 2026-11-19 the red text alone said so, at the
bottom of a long panel, and was missed (the user: "A popup should at
least be shown rather than hiding an error in red text at the bottom of
the UI").

## The camera

The camera is flown.

| | |
|---|---|
| Right-drag | look around, as far as right over backwards |
| Middle-click | turn to face what the cursor is on |
| W A S D | move the way it looks, and sideways |
| Space or E, Q | rise, sink |
| Shift held | fly faster |

The rulers give the form's lengths in microbricks. The floor lies under
the lowest brick of any form in the workspace. A landscape's lowest brick
is the foot of its edge, which comes down as deep as its deepest pond, so
the floor is where the game's ground would be under it.
**Floor below form** lowers the floor so a form can be looked at from
underneath. The floor is see-through from below, and lowering it changes
no bricks.

## Screenshots

**Save screenshot**, or **F12**, saves a picture of the window as
`brickloft-1.png`, `-2` and so on in the folder `brickloft` inside your
pictures folder (`Pictures/brickloft` in your home folder on Windows,
macOS and Linux). On Windows the picture is also put on the clipboard,
ready to paste, which replaces a form copied there with Ctrl+C.
**Shift+F12** leaves the panel out and takes the view alone, and copies
it the same way. The browser
page cannot write files, so it has neither.

## Recording a GIF

**Record GIF**, or **F11**, starts recording the window as an animated GIF.
The button then reads **Stop recording**, and it or F11 again stops the
recording and saves it. **Shift+F11** records the view alone, without the
panel. The browser page cannot write files, so it has no recording.

While it records, a red dot in the top right corner of the view shows how
long the recording has run and how many pictures it has taken, and for the
first few seconds where the file is going. The dot is drawn after each
picture is taken, so it is never in the recording. A notice over the view,
such as the one Ctrl+D puts up, is part of the window and is recorded when
the panel is.

The file is saved beside the screenshots, in `Pictures/brickloft`, as
`brickloft-2026-11-16-143055.gif`: the date and time the recording began.
The time is universal time (UTC), so it differs from your clock by your
time zone's offset; its purpose is to sort recordings in the order they
were made. When the recording stops, a notice says where the file is, how
long it plays, how many pictures it holds and how large it is. The saved
file is also put on the clipboard as a file, as Explorer's Copy does, and
the notice says so: paste it into a message or a folder and it keeps its
animation (a picture on the clipboard would be its first frame alone).
This is on Windows only; an editor run hidden, as agents and tests run it,
leaves the clipboard alone.

Three settings under the button apply to the next recording:

| Setting | Choices | What it changes |
|---|---|---|
| Size | Full size, Half size, A third | Each pixel of the recording is the average of a square of 1, 4 or 9 of the window's pixels. Half size, the usual one, has a quarter of the pixels of full size and under half the file. |
| Rate | 10, 20 or 25 a second | How often a picture is taken. 20, the usual one, is every third frame of a display that shows 60. |
| Longest recording | 0.5 to 10 minutes, by halves | Where a recording stops by itself; 1, the usual one. The largest its file may grow is scaled with it, 64 MB a minute, and the line under the slider says both. Kept on this computer. |

Pictures are taken by the clock and not by counting frames, and each is
shown for the time that passed before the next. A slow frame therefore
costs the recording a picture and never speeds it up: a recording plays for
as long as it took to make.

A recording holds only what changed. While nothing in the window changes
no picture is written and the last one stays on show, so five minutes of a
still view would be no larger than one picture. When something does
change, only the rectangle that holds the change is written. Ten seconds
of a form being edited came to about 150 KB at half size in a window of
1920 by 1009 pixels. Ten seconds of the camera flying round the same
forms, where most pixels change in every picture, came to 7 MB (16.5 MB at
full size, 4.2 MB at a third).

A GIF holds 256 colours. They are chosen to fit what is being recorded, so
a flat face stays one flat colour. If a picture brings colours the chosen
ones are far from, such as a form of a new colour, the colours are chosen
again from that picture on. A pixel that did not change is never written
again, so nothing that stands still can flicker.

A recording stops by itself, and says so, when it has run for its
**Longest recording** or its file has reached 64 MB for each of those
minutes (at full size, a camera that never rests reaches that after about
40 seconds of each minute). It also stops if the window changes size,
because a GIF has one size throughout. A minimised window is not drawn, so
the recording holds its last picture until the window is back. Closing the
editor while it records finishes the file first.

## Reports

**Save report** asks which report to write, in a drop-down, **Settings
only** (first) or **Cell by cell**, and then writes it to
`brickloft-report-1.txt`, `-2` and so on in the folder `brickloft` in the
system's temporary folder, and says where (in the browser, it copies it to
the clipboard). **Cancel** or Escape writes nothing. **Clear reports**
deletes every report there and nothing else.

**Settings only** builds nothing, so it is written at once for any form,
however far over **Most cells in one form**. Its first line says it is
settings only. It holds the form's settings as a save writes them, so it
can be rebuilt from the command line as the other report can, with each
comma setting's values (`maze = theta,6,...`) named one to a line under
it (`#   rings = 6`).

**Cell by cell** builds the form again, so a form too large to build is
refused, as its build is. It holds the form's settings, its bricks, the
cells where bricks and form disagree most, the share of its surface within
10, 20, 30 and 45 degrees of the true surface, and drawings of cuts through
bricks and form together. It can be rebuilt and re-measured from the command
line (see [development.md](development.md)), which is how fits are compared
before and after a change.

If the editor ever closes by itself, it first writes what went wrong to
`brickloft-crash.txt` in the same folder. Each crash adds a record: the
time, the program's version, the fault's message, the line of the program
it happened on and the calls that led there. The editor sends the file
nowhere. It is the thing to send with a report of a crash, since a window
has no console to show the message in. The file is started afresh once it
passes a megabyte.

## Every key and mouse action

| | |
|---|---|
| Click a form | edit it |
| Drag a form by its bricks | move it within its grid |
| Drag a form | move it, into another form if that is where, and join the two |
| Ctrl + drag a form | move it onto or beside the forms in its way, not joined (for placed bricks, Ctrl keeps their height instead) |
| Drag a dot | reshape the form; on a cube, move one side |
| Drag an arrow | move the form being edited and any picked with it |
| Drag a ring | turn the whole grid |
| Alt + click a lawn | touch its ground with the brush (nothing on any other form) |
| Alt + right-click a touch's orange dot | take the touch off |
| Shift + click another form | pick it as well as the one being edited |
| Ctrl+A | mark every form |
| Ctrl+C, Ctrl+V | copy, paste |
| Ctrl+D | duplicate the form being edited |
| Ctrl+Z, Ctrl+Y | undo, redo |
| Delete, Ctrl+X | remove the form being edited, or the bricks picked in a Bricks form; one step to undo. Ctrl+X deletes and does not cut: the clipboard is left as it was |
| Drag a brick from the palette into the view | place it (see [Placing bricks](#placing-bricks)) |
| Click, Shift + click a brick of a Bricks form | pick it, add it to those picked |
| Drag a picked brick, or one of its arrows | move the picked bricks; with Ctrl, at their height |
| Drag a light blue dot of a picked brick | resize that side |
| Shift + drag a light blue size dot | scale the whole form, width, depth and height together; one step to undo |
| The pipette beside a colour, then a brick | take that brick's colour; Escape cancels |
| Escape while a brick from the palette is carried | put it back |
| X, Y, Z (Shift for back) | turn the picked bricks a quarter turn |
| R, Numpad 7 | turn the form, or the picked bricks, a quarter turn clockwise seen from above; one step to undo |
| Numpad 9 | the same, anticlockwise |
| Hold R, point at a face of the cube, let go | stand the form, or the picked bricks, with its top towards that face; Escape cancels |
| Ctrl + scroll | resize a circle, sphere, pyramid, cube, plant, piece of furniture or model from a file |
| Drop a `.glb`, `.obj` or `.ply` file on the window | build it (see [Meshes from files](#meshes-from-files)) |
| Right-drag, middle-click | look around, face the cursor |
| W A S D, Space, E, Q | fly |
| Shift held | fly faster |
| F12, Shift+F12 | save a screenshot and copy it to the clipboard, with or without the panel |
| F11, Shift+F11 | start or stop recording a GIF, with or without the panel |
| Enter or Escape | close a message |
