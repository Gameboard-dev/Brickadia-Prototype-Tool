# Letting Claude drive the editor

The editor can be driven by Claude. With the connection switched on, Claude
adds forms to the workspace, changes their settings, colours and grids,
measures them, moves the camera and takes screenshots, and you watch each
change happen in the editor's window.

<img src="images/editor.png" width="700" alt="The editor with the box Let Claude drive the editor ticked at the top of the panel, and a torus Claude has built">

The connection uses the [Model Context Protocol](https://modelcontextprotocol.io)
(MCP), the standard way for an AI assistant to call tools that a program
offers. The editor is the MCP server and offers twenty-seven tools. Claude Code, or
any other MCP client, is the client that calls them.

- [What Claude can do](#what-claude-can-do)
- [Setting it up](#setting-it-up)
- [For automated testing](#for-automated-testing)
- [The tools](#the-tools)
- [Coordinates](#coordinates)
- [Security and privacy](#security-and-privacy)
- [How it works](#how-it-works)
- [Limits](#limits)

## What Claude can do

Claude works on the same workspace you do, through the same code. A form
Claude adds is fitted with bricks, drawn, and added to the undo history
exactly as if you had added it, so **Ctrl+Z** takes back a step Claude
made. Each call is named at the top of the view as it happens ("Claude: add
form"), so a change you did not make is never unexplained.

Claude sets values exactly where the mouse sets them approximately. It can
give a radius of 12.5 microbricks, turn a grid by 22.5 degrees about one
axis, or set two forms 4 microbricks apart, and it can read back each
form's brick count and discrepancy to check the result and correct it.
Because it can also move the camera and take a screenshot, it can look at
what it has built before deciding what to change.

Requests that work well:

- "Build a dome 30 microbricks across with a red to yellow blend."
- "Make the arch twice as wide and put a torus round its base."
- "Turn the ring 30 degrees about X on a grid of its own."
- "Fly the camera round the build and tell me which part looks roughest."

## Setting it up

The connection is off until you switch it on, and it is off again each time
the editor starts.

1. Start the editor and tick **Let Claude drive the editor** at the top of
   the panel. The panel then shows the address it is listening at,
   `http://127.0.0.1:7878/mcp`.
2. Tell your MCP client that address. For Claude Code, run this once in a
   terminal, from any folder:

   ```sh
   claude mcp add --transport http brickloft http://127.0.0.1:7878/mcp
   ```

   The panel shows the same command in a box to copy.
3. Start Claude Code and ask it to build something. It finds the editor's
   tools by itself.

The steps are the same on Windows, macOS and Linux. Nothing in them depends
on where the editor is installed, because the client reaches the editor by
its address and never by a file path.

To have the editor listening from the moment it opens, for a script that
starts the editor and Claude together, start it with `--claude`:

```sh
brickloft --claude
```

Other MCP clients take the same address. In a client configured by a JSON
file, the entry is a server of type `http` with the URL above.

`--port N` makes the editor listen on port N in place of 7878, and so does
the environment variable `BRICKLOFT_MCP_PORT`; the panel then shows that
port's address.

## For automated testing

An agent that tests the editor runs an editor of its own, hidden, so that
no window opens on your screen and your editor's port is left to you.
Before the hidden mode, an agent's editor opened in front of you and
listened on 7878, so your clicks could reach the agent's session.

1. Start the editor with its standard output read:

   ```sh
   brickloft --claude --hidden --port 0
   cargo run --release -p brickloft-editor -- --claude --hidden --port 0   # the same, from the source
   ```

2. Read the port it took from the line it prints, `brickloft mcp port 51234`.
3. Connect an MCP client to `http://127.0.0.1:51234/mcp`, or post JSON-RPC
   messages there as [editor/tests/hidden.rs](../editor/tests/hidden.rs)
   does, and call the tools. `take_screenshot` returns the hidden editor's
   frame, 1280 by 800 pixels unless `--size` gave another size.
4. Call `quit` when done. The editor closes once the answer has been sent.

`quit` closes only an editor started with `--hidden`. An editor with a
window is yours, and the tool refuses to close it. A hidden editor that
has had no request for 20 minutes closes itself, so an agent that stopped
without calling `quit` does not leave one running unseen.
[development.md](development.md#run-it-hidden-for-tests) describes the
options and what a hidden editor cannot do.

## The tools

| Tool | What it does |
|---|---|
| `get_workspace` | Lists every form: its settings, colour, grid angle, position, the box its bricks fill, its brick count (with how many are poles, round or octagonal bricks, `round_bricks`) and its discrepancy; for the landscape being edited, its edge (`landscape_edge`) why its ground is not as deep as dug (`depth_held_because`), and what a bound on its plants' bricks left out of its last randomize_lawn (`plants_held_because`); for the form being edited, how high an arch on legs stands above their floor (`pillar_height`), why it was built in bricks larger than a microbrick (`size_set_because`), why a plant's ivy was unticked where it could not be grown (`ivy_set_because`), and a Canvas's settings, picture and generator job (`canvas_picture`, see [Canvas](#forms-and-their-settings)); a plant still being built behind the window is `still_building`, with no bricks yet, and `forms_still_building` counts them. It waits for none of them. Beside the forms, `most_cells_in_one_form` is the panel's setting of that name, the most cells a form may span at its brick size. A form over it at single microbricks is built in larger bricks, and refused as too large only where even the coarsest size it may be built in is over. And `most_plant_bricks` is the panel's **Most plant bricks**, the most bricks `randomize_lawn` gives a landscape's plants; it is set in the panel only, as `most_cells_in_one_form` is. `rest_in_background` is the panel's **Rest in the background** (or `--rest-in-background`), and `frames_rested` counts the frames that drew nothing because of it ([features.md](features.md)). |
| `add_form` | Adds a form of a given kind with given settings, colour and position. The camera turns to face it. |
| `update_form` | Changes one form's settings, colour or position. Only what is given changes, but for the colours that come with a change of form or texture (below). With `wait: false` the form being edited is built behind the window (see [Long work](#long-work)). |
| `remove_form` | Takes a form out of the workspace. |
| `select_form` | Makes a form the one being edited, so its dots and settings show, and turns the camera to face it. |
| `measure_between` | Gives the offset and distance between two forms' centres and the gap between their boxes along each axis. |
| `get_camera` | Gives the camera's position and the direction it looks in. |
| `move_camera` | Sends the camera to a place, or along a path of places, looking at a chosen point at each. |
| `take_screenshot` | Returns a picture of the editor's window as a PNG image, with the panel or without it. It waits up to 20 seconds for forms still being built behind the window (a landscape's plants), and past that says beside the picture how many are missing from it. |
| `start_gif` | Starts recording the window as an animated GIF in the editor's pictures folder, with the panel or without it. |
| `stop_gif` | Stops the recording and says where the file is, how long it plays and how large it is. |
| `set_view` | Switches the rulers, rings, arrows and dots on and off, lowers the floor, and sets the brick bar's search. |
| `move_point` | Moves one of the points a form is drawn through (a yellow dot), leaving the others where they are. |
| `add_pull_point` | A landscape only: touches a lawn's ground with its brush (an orange dot), as Alt + click and a drag do. Any other form is refused. |
| `move_pull_point` | A landscape only: changes what one touch of the brush does, or with `to` moves it over the ground as dragging its dot does: a river's control point bends the river, a point of a pond's shore goes out or in along its own way, a pond's touch moves the pond; a river that runs into a pond stays joined to it. |
| `remove_pull_point` | A landscape only: takes one touch off, so the ground is as the other touches leave it. |
| `clear_plants` | A landscape only: takes away every plant randomize_lawn set on it, those changed since among them, and keeps plants added by hand. One step to undo. |
| `level_arch_feet` | Sets an arch's two feet at one height, the mean of their two, each where it is across, so the span is unchanged. One step to undo. |
| `set_pillar_height` | Raises or lowers an arch with legs so that its feet stand a given height above the floor its pillars reach, the pillars filling the space between. The whole arch moves, its points unchanged; feet at different heights keep their difference, the lower one set. One step to undo. |
| `line_up_arch` | Gives an arch that stands at an angle to its grid a grid of its own, turned to line it up, so that it is fitted smoothly. Its feet stay where they are. |
| `list_meshes` | Lists the mesh files in the editor's imports folder by name and size. These are the only files an `imported` form can be built from. |
| `list_brick_assets` | Lists every brick a Bricks form can hold, with its size rule. |
| `list_bricks` | Lists a Bricks form's bricks by number: asset, orientation, low corner, size, colour, material. |
| `place_brick` | Puts one brick into a Bricks form at a given place, size, turn and colour. |
| `move_bricks` | Moves bricks of a Bricks form by whole or half microbricks. |
| `resize_brick` | Gives one brick a new size, as the game resizes its asset: the studded brick, ramp and ramp corner by studs and plates. |
| `turn_bricks` | Turns bricks a quarter turn about x, y or z. |
| `delete_bricks` | Takes bricks out of a Bricks form. |
| `pointer` | In a hidden editor only: presses, moves and lets go of the mouse at pixels of the window, or presses and lets go of one of a few keys (`key_down`, `key_up`: R, X, Y, Z, Escape, 7, 9, Numpad7, Numpad9), one step a frame, through the same handling as the player's, to test it. Pixels count from the window's top left, as in a full-width screenshot. |
| `get_jobs` | Lists the long work under way: each job's name, stage, how far it has got, how long it has run, and the word `cancel_job` takes to stop it (see [Long work](#long-work)). |
| `cancel_job` | Stops a job that `get_jobs` lists, leaving the workspace as it was before the job began. |
| `save_world` | Saves what Copy to Clipboard would copy (the form being edited and any picked with it) as a Brickadia world, `<name>.brdb`, in the game's worlds folder, as **Save as World** does (see [Saving a world](#saving-a-world)). A world of that name already there is refused, naming it, unless `replace` is true. The world's lowest brick is set on the game's ground, and `z_offset` (microbricks) raises or sinks it from there. Returns the file's path, its bricks, its size and how far it was raised. |
| `generate_canvas_picture` | Draws a picture for the Canvas being edited with the picture generator on this computer, from a prompt, and lays it on the Canvas. Returns at once; `get_workspace`'s `canvas_picture` tells how far the job has got. Refused on a form that is not a Canvas, or when the generator is not running (see [generator.md](generator.md)). |
| `open_canvas_image` | Lays a PNG or JPG file on the Canvas being edited, as dropping it on the editor does. Refused on a form that is not a Canvas. |
| `quit` | Closes a hidden editor once the answer has been sent (see [For automated testing](#for-automated-testing)). An editor with a window refuses. |

The brick tools refuse a change whole, saying why, if it would overlap a
brick on the form's grid or make a size the game has not got of an asset.

A brick's place is in microbricks of its form, as every length the tools
take, and each number is whole or ends in a half: `place_brick`'s `at`,
`move_bricks`'s `by` and the low corner `list_bricks` gives. A brick stands
on half microbricks, the game's own unit for where a brick stands, so that
it can be centred on a brick of the other parity (the user, 2026-11-18).
A 1x1 round brick, 5 across, stands centred on a 2x2 plate whose low
corner is at 0, 0, 0 with `"at": [2.5, 2.5, 2]`. A number such as 2.25 is
refused, saying why. Sizes stay in whole microbricks, in the steps
`list_brick_assets` gives.
The panel's **Form** list has no Bricks entry, since the palette over the
view makes a Bricks form when a brick is dropped, but `add_form` with
`form = bricks` still starts one, holding one microbrick, for these tools.

The tools that only ask (`get_workspace`, `take_screenshot`,
`measure_between`, `get_camera`, `list_meshes`, `list_brick_assets`,
`list_bricks` and `get_jobs`) carry MCP's
[`readOnlyHint`](https://modelcontextprotocol.io/specification/2025-06-18/server/tools)
annotation. The editor reads the same mark: it says over the view what
Claude did with every other tool, and nothing for these.

### Long work

A change made through the tools is built before the answer is sent, so
the workspace Claude is told about is the one on screen. A large form can
take seconds to build: a tree six times its usual size takes about two.
While the editor carries out one call it does nothing else, and the
window is not drawn.

`get_jobs` lists the work under way, as the progress bar over the view
shows it (see [features.md](features.md#progress-bars)):

```json
{"jobs": [{"name": "Building the oak", "stage": "fitting", "fraction": 0.301, "seconds": 1.0, "cancel": "build"}]}
```

`fraction` is how far the job has got, from 0 to 1, or `null` where it is
not measured. `cancel` is the word `cancel_job` takes to stop the job, or
`null` where the job cannot be stopped and leave the workspace as it was.
An empty list means nothing is under way.

`get_jobs` is answered on the connection's own thread, from a list the
editor keeps current between frames, and not by the frame loop. So it is
answered even while another call is being carried out, and that call is
listed as `Carrying out update_form`, with how long it has run and no
fraction, since one call may build several forms in turn.

`update_form` with `wait: false` changes the form being edited and
answers at once. The form is then built behind the window, as a change
made in the panel is, with its progress bar, and the answer says so under
`building`. Until the build is done, the workspace has the bricks the
form had before. To wait for it, call `get_jobs` until the list is empty,
and then `get_workspace` or `take_screenshot`. `cancel_job` with `build`
puts the form back as it was. A form other than the one being edited is
built before the answer whatever `wait` says.

A landscape's plants are the exception: `randomize_lawn` answers as soon
as they are set down, and they are built behind the window, many at once,
as the panel's Randomize builds them. Its `landscape` says how many are
`plants_still_building`; `get_workspace` marks each `still_building` until
its bricks come, and answers at once. The bricks come in waves, at most
one a second and each once the join of the lawn and the plants before it
is put together, so a plant built may be `still_building` for a second
or two more; the last are given at once. `get_jobs` lists them as `Building
the plants`, and `cancel_job` with `plants` takes the Randomize back.
`take_screenshot` waits for them, for up to 20 seconds, so that the picture
is of the landscape with its plants.

The lawn itself is composed, built and planted on a thread of its own,
as the panel's Randomize does it, and the frame loop goes on meanwhile
(`get_jobs` lists `Composing the landscape`, which `cancel_job` with
`plants` stops); the call is answered once the landscape is made, with
the same answer as before. Another `randomize_lawn` while one is composed
is refused at once. A lawn changed meanwhile by another call keeps the
change, and the Randomize answers that it was not made. Composed in the
call, a lawn 1000 by 800 held the frame loop for 3 to 4.6 s. On a lawn 1000 by 800 with every
slider at 100 (3.3 million plant bricks) the picture is finished, the
last join come, 11 to 13 seconds after the Randomize on a desktop with
16 threads; on a usual lawn, a second or two.

`cancel_job` also stops the other work a player may start: `plants`
takes back a Randomize while its plants are being built, `search` stops a
search for the best fit, and `mesh`, `report`, `copy` and `world` stop a
mesh file being opened, a report being written, a copy to the clipboard or
a world being saved from the panel.

### Saving a world

`save_world` takes `name`, which it needs, `replace`, false unless
given, and `z_offset`, 0 unless given. It writes the bricks a copy would copy as a Brickadia world in the
game's worlds folder (`%LOCALAPPDATA%\Brickadia\Saved\Worlds`), where the
game lists it, for builds too large for the game to paste as a prefab.
The world is lifted (or lowered) whole so that its lowest brick rests on
the game's ground (z = 0 in the file), as **Save as World** does, so that
a landscape's river and pond beds are not sunk below it. `z_offset` raises
it that many microbricks above the ground, or sinks it if less than 0,
whole or ending in a half (`2.5`; `2.25` is refused). The answer gives
`z_offset` and `raised`: how many microbricks every brick moved up from
its height in the editor, the lift to the ground and the offset together.
The name is cleaned as the panel cleans it (characters Windows does not
allow in a file name are left out; see
[features.md](features.md#saving-as-a-world)), so it cannot name another
folder. A world of that name already there is refused, saying so, and is
replaced only with `replace: true`: ask the player before replacing one,
since it may be one of their own worlds. If the game's folder is not
there, the world is saved in `Documents/brickloft/worlds` and
`outside_the_games_folder` says why. The call waits for any plants still
being built; the save itself takes about half a second for 113,000 bricks.

### Forms and their settings

A form is named by its **index**, its place in the list `get_workspace`
returns, with the form being edited at index 0. Adding, removing or
selecting a form changes the order, so every tool that changes the
workspace returns the whole list again.

Settings are given as names and values, and they are the same settings a
saved form holds. For example, this call adds a hollow dome:

```json
{
  "name": "add_form",
  "arguments": {
    "settings": { "form": "sphere", "radius": 15, "thick": 3, "fill": false, "cut": [0, "inf"] },
    "colour": { "mode": "blend", "colours": ["#c0392b", "#f1c40f"], "runs_along": "z" }
  }
}
```

The settings Claude can give:

| Setting | Meaning |
|---|---|
| `form` | `arch round`, `arch pointed`, `arch triangular`, `arch elliptical`, `arch catenary`, `arch conic`, `circle`, `spline`, `spline pulled`, `sphere`, `revolve`, `pyramid`, `cube`, `tree`, `landscape`, `furniture`, `maze`, `pillar` or `imported`. `spline pulled` is a Bézier curve, the Spline form's Bézier mode. `arch conic` is a foot, a control point and the other foot, its weight the second of `weights`; given its feet alone it is the parabola of its rise. `bezier` and `arch parabolic` are refused with what to send instead: they became `spline pulled` and `arch conic` on 2026-11-18, and the editor reads no save from before. |
| `points` | The form's own points as `[x, y, z]`: an arch's feet, a centre, a cube's middle, or the points of a curve or profile. A form added without points starts where the editor would start one. Points are kept as given: a spline whose points are far apart gains no others, as it does in the editor when a drag of one of its dots ends. |
| `radius`, `rise`, `thick`, `depth` | Sizes in microbricks |
| `fill`, `tube`, `closed` | Solid or shell, round tube or flat band, closed loop |
| `stretch`, `cut`, `plane`, `weights` | Stretch per axis, the part of a sphere to keep, the axis a circle faces, a Bézier curve's pull at each point or a conic arch's weight |
| `radius` and `stretch` of a `cube` | `radius` is half the cube's side, and `stretch` scales it along x, y and z. A floor 40 by 30 and 2 deep is `radius` 20 with `stretch` `[1, 0.75, 0.05]`. Each length is rounded to a whole microbrick. A stretch below a twentieth (0.05) is taken as 0.05, so a side is at least a tenth of `radius`: for a slab thinner than that, make `radius` half the thinnest side and stretch the others up (81 by 3 by 81 is `radius` 1.5 with `stretch` `[27, 1, 27]`; `radius` 40.5 with `stretch` `[1, 0.037, 1]` is built 4 deep). With `fill` false the cube is hollow, with walls `thick` on every side. `depth`, `tube` and `plane` do nothing to a cube. |
| `mirror`, `flip`, `turned` | Mirroring per axis, flipping per axis, quarter turns |
| `pulls`, `pull_reach` | A landscape only: the touches of its brush, and the range of a touch saved without one. Any other form given `pulls` is refused. |
| `tree` | `[kind, seed, fullness, count, bend, extras]` says which plant a `tree` form is (a tree, a bush or a flower); only the kind is needed (see below) |
| `hedge` | `true` builds an arch as clipped hedge, grown as the `tree` setting says a hedge is (`hedge,seed,fullness,count,bend,extras`); `false` for plain brick |
| `bloom` | `[flower, tilt, turn, stem, fallen]` says which flower a `tree` of the kind `flower` is and how it lies; only the flower is needed (see below) |
| `pot` | `[shape, plant, height, lattice, slats, climber, cover]` says how a plant in a pot is made: a `tree` of the kind `potted`, `basket`, `windowbox` or `trellis` (see below) |
| `trunk` | `0` to `100`: how tall a trunk a `yucca` or an `aloe` stands on, branching into rosettes (a Joshua tree, a quiver tree); 0 for a rosette on the ground |
| `vine` | what a `vine` climbs: `wall` or `post` |
| `furniture` | `[kind, seed, board, shelves, spacing, bay, plinth, back, moulding, books, count, choice, second, extra, shine, span, bevel]` says which piece a `furniture` form is; only the kind is needed (see below) |
| `stones` | `[size, gap, uneven, seed]` lays a flat band, a filled outline or a cube as stepping stones; a `gap` of 0 fits the stones together; `none` for solid brick |
| `mosaic` | `[style, size, bevel, border, seed]`, with as many as wanted of `mortar, stagger, upright, uneven_along, uneven_across, sunk, horizontal_stagger, vertical_stagger` after it, lays a form as a pattern of tiles; `none` for no pattern (see below) |
| `glass` | `[width, height, post, rail, corners, frame, floor, kind, subject, piece, lead, colours, border, seed]` glazes a sphere, an arch, a cube, a circle or a spline lying flat with panes of the game's glass in a frame, plain or stained; `none` for none (see below) |
| `pillar` | `[order, square, fluted, base, composite, pedestal, entablature, shafts, count, spacing]` says which pillar a `pillar` form is; only the order is needed (see below) |
| `legs` | `[ground, impost, plinth, column]` stands an arch on pillars to the ground; `none` (the usual) for none (see below) |
| `rotunda` | `[elongate, roof]`: how a sphere stretched past round is drawn out, and a round greenhouse's roof (see below) |
| `on_grid`, `grid_degrees`, `grid_at` | Which grid the form is on, the grid's angle in degrees about x, y and z, and where the grid stands |
| `group` | The group the form is in, `0` for none: the forms of a prefab of several grids pasted from the game, which a drag in the editor moves together (a move through MCP moves only the form named) |
| `blend` | Joins the form to the forms it stands in: `0` for a sharp crease, up to `6` for a fillet that many microbricks wide, `none` for a form that stands apart (see below) |
| `carve` | `true` takes a joined form away from the forms it joins and builds none of its own bricks; `false`, the usual, adds it (see below) |

Settings that were removed are refused by name, saying the setting no
longer exists and what is done instead: `max_ext` (Longest brick),
`grain` (Brick size), `budget` (Brick budget), `simplify` and `wedges`
(Use ramps and corner pieces). A save that carries one is refused the
same way.

Forms are fitted one at a time, so two forms set in the same place
overlap, and the game refuses a brick that overlaps another. To build one
thing out of two forms, give the second a `place` partly inside the first
and a `blend`. The two are then fitted as one solid where they meet (see
[features.md](features.md), "Joining forms"). A joined form must stand a
whole number of microbricks from the form it joins along every axis, so one
given a `place` half a microbrick off is moved by that half, and the
workspace that comes back says where it stands. A pattern, a plant or a piece of
furniture is joined by cutting alone, whatever its `blend`. A `blend` outside 0 to 6 is
refused.

To cut a window or a hole, give the cutting form a `place` inside what it
is to cut, a `blend` and `carve: true`. It is taken away from every form on
its grid that it reaches, and `blend` is then how far the rim of the hole
is rounded. The form stays in the workspace, listed with the bricks it
would have had, and can be moved or reshaped like any other.

```json
{ "name": "add_form", "arguments": {
    "settings": { "form": "cube", "points": [[0, 0, 0]], "radius": 5, "fill": true, "blend": 0, "carve": true },
    "place": [2, 0, 18] } }
```

A colour has a `mode` (`one`, `blend`, `stripes` or `pattern`), one to eight
`colours` written `#rrggbb`, the axis it `runs_along`, and a
`stripe_width`. The mode `pattern` gives each brick the colour its pattern
gives it: the first colour is the ground or the mortar, and the others are
shared among the pattern's parts.

A colour written `#rrggbbaa` has an alpha, `ff` opaque and `00` clear. A
brick whose colour has an alpha under `ff` is written to the game as its
Glass material, at an intensity of 0 (opaque) to 10 (clear) from the
alpha, rounded to the nearest of those eleven steps: `80` is 5 and `33`
is 8. Alphas from `f3` to `fe` are glass at 0, not seen through but with
the glass's shine. A blend fades the alpha along with the hue. The
workspace gives an opaque colour as `#rrggbb` and any other as
`#rrggbbaa`, so a form whose colours are all opaque is told back as it
was before colours had an alpha (see
[features.md](features.md#transparency)).

`tree` names the kind first: `pine`, `palm`, `oak`, `beech`, `boxwood`,
`hedge`, `hydrangea`, `peony`, `sunflower`, `tulip`, `petunia`, `reeds`, `birch`, `willow`, `datepalm`, `scotspine`, `cypress`, `yucca`, `daisy`, `daffodil`, `bed`, `cherry` or `flower`; the cacti and succulents `saguaro`, `organpipe`, `barrel`, `candelabra`, `pricklypear`, `agave` and `aloe`; the fungi `flyagaric`, `porcini`, `chanterelle` and `bracket`; or `vine`, the climbing vine.
Whatever follows it replaces that kind's usual
settings in order: the seed, how full (0 to 100), how many (a pine's
tiers, a palm's fronds, an oak's main limbs, a boxwood's stems, the plants
along a hedge, a hydrangea's heads, the flowers in a clump, a stand's
stems), how bent (0 to 100: a pine's droop, a
palm's lean, an oak's gnarl, a hedge's looseness, how open a peony or a
tulip is, a sunflower's nod, how far petunias trail, reeds' sway) and 1 or 0 for its extras (a star and baubles, coconuts,
an oak or beech bare, berries on a boxwood or hedge, plumes on reeds). A seventh number, `girth`, is a tree's trunk width, 10 to 200 as a percentage of the usual, 100 if not given. A pine takes four more for its decorations: baubles (0 to 100), tinsel (1 or 0), lights (0 for none, 1 for a string, 2 for candles) and whether the lights shine in the game (1 or 0), then `hang`, how far out the tinsel hangs (40 to 110, a percentage of the way from the stem to the ends of the boughs, 80 if not given). Its `extras` is the star. Then `ivy` (1 or 0, 0 if not given): ivy up the trunk and main limbs of an oak, beech, birch or Scots pine 40 tall or more whose trunk is 4 cells across or more at its foot, or vines (lianas) climbing a kapok 70 tall or more and hanging from its limbs; on any other plant, or one too small, it is unticked as the plant is built and `get_workspace` says why under `ivy_set_because`. After it, `growth` (0 to 100, 50 if not given): with `ivy` ticked, how far the ivy has grown (0 a few strands at the foot of the trunk, 100 the whole trunk and every main limb, thicker) or how long a kapok's vines are (how far they run along its limbs and hang from them, at 100 to near the ground). Last, `stems` (1 to 4, 1 if not given): a banana's stems in its clump, the mother plant and up to three shorter suckers round it; with `extras`, each stem 0.7 of the tallest's height or more carries its own bunch. A
hedge or reeds given two or more `points` lies along the curve
through them, closed into a ring with `closed`. `move_point` moves one of
them. With one point it is straight along x, `stretch` `[n, 1, 1]` times
as long as `radius`. `protrude` true gives a hedge or reeds sharp corners at its
points, and `tube` true on a plant writes its greenery to be walked
through. `closed` true on a cherry scatters fallen petals under it.
`"tree": "grass"` is refused with a message: a lawn is the form
`landscape`. The form may be written `tree` or `plant`. `"tree": "oak"` is the oak as the editor starts one and
`"tree": ["palm", 3]` the third palm. A tree's height is `rise` and its
spread `radius`. Added with neither, it is its usual size, a pine 140
microbricks tall, and comes in its kind's own eight colours with the mode
`pattern`. A tree is tens of thousands of bricks and takes up to a second
to build, so a call that changes one takes that long to answer.

The form `landscape` is a lawn, which was the Plant form's grass until
2026-11-18. It is the area inside its `points`, which are its edge
(three or more, `closed` true), with `rise` the length of its blades.
Given one point, it is the lawn the editor starts, 216 by 144 round it.
A `radius` given is a reach past its points, and it is made the area
that describes, with points of its own round it. `grass` holds its own
settings in order, as the table of its values below gives them, each
left out as its row says. A landscape of plates is put on the
world's stud grid, its place a whole number of studs (10 units) across
and plates (4 units) up, when it is added, made plates or moved. Ground dug below the lawn's
level takes the edge down with it, so that the lawn's lowest brick is the
edge's foot. With the slope on, the bank goes on past the outline down to
the deepest bed, and the landscape grows outward by it, (deepest + 2) /
slope past its points. The grown ground is landscape like the rest:
`add_pull_point` shapes it, and digging it grows the landscape further.
No water stands on it. With the slope off, the soil at the outline is a
wall down to the deepest bed. Dug deeper than its Max depth, the ground
stops there. For the landscape being edited, `get_workspace` gives
`landscape_edge`: how far it grew past its points (`grown_past_points`)
and where its edge is at each point (`dots`, as the editor draws its
yellow dots), out by the growth and in where Curviness rounds a corner.
While the brush digs deeper than Max depth, `depth_held_because` says
how deep it digs and where the ground stops. On a landscape, and on no other form, `add_pull_point` is a
touch of the brush that shapes its ground: `at` is where, and `pulled_by`
is `[range, flatten, amount]`, with `flatten` 0 for a push (a negative
amount pushes down), 16 to flatten the ground to the height `amount`, and
32 more for a sharp edge. A touch with a negative amount digs, and a
hollow deeper than the water stands is a pond. A lawn takes 480 touches.
Raised ponds each stand at their own height, with a stream from each down
to the nearest water that stands lower and a waterfall wherever that
stream goes over a cliff. `randomize_lawn` with a lawn's `index`, and a
`seed`, a `foliage` of 0 to 100 (every group's density, if given) and a `facing` in degrees if wanted, makes
the lawn a landscape and returns the workspace with `landscape`: the seed,
the touches and ponds, `waterfall_height`, `facing`, each plant's
kind, place, height and spread, and how many are `plants_still_building`
(see [Long work](#long-work)). `clear_plants` takes them away again,
changed or not, and keeps plants added by hand. A landscape given a new
`climate` by update_form is planted again with that climate's plants, on
the same ground from its last seed, as the panel's Climate list does;
one given settings that move ground its plants stand on (`island` on or
off, `edge`, `slope`, `curvy`, `rough`, `seed`, `style`) is planted again
on the new ground from the same seed. Either keeps the plants changed or
added since, and is one step to undo with the change. The fall faces `facing`, or the way the
lawn's last landscape faced, or at the first call the way the camera
looks; the facing is kept for the next call. The same seed and facing on
the same lawn give the same landscape.

<!-- rows of grass -->
| Value | Meaning |
|---|---|
| `seed` | 1 if not given: which lawn: any whole number, each other blades and stones on the same ground. |
| `water` | 0 to 40 (3 if not given): how far below the lawn water stands, 0 for none. The ground may be dug below the lawn's level: a hollow deeper than `water` is a pond, with sand at its bank, stones on its bed, water to the level, and reeds round it as thickly as `reeds` says. |
| `cliffs` | 0 to 3 (0 if not given, 2 for a lawn the editor starts): how readily steep ground is a cliff, 0 for never: past a first steepness the ground is bare soil and past a second it is rock in ledges, at 52 and 68 degrees for 1, 45 and 61 for 2, 36 and 53 for 3. |
| `raised` | 1 or 0 (0 if not given): raised ponds: a hollow on raised ground holds a pond of its own, each at the height its own rim gives it, and a stream runs downhill from it to the nearest water that stands lower, going over any cliff on the way as a waterfall with white water where it lands (the levels follow the sculpted ground; none is typed). |
| `reeds` | 0 to 10 (1 if not given, 2 for a lawn the editor starts): how thickly small stands of curving reeds stand round a pond. |
| `frozen` | 1 or 0 (0 if not given): its water is written as ice, with collision on. |
| `passable` | 1 or 0 (1 if not given): 1 writes its tufts of grass with collision off so a player walks through them onto the plates, and 0 makes them solid. |
| `foliage` | 0 to 100 (50 if not given): how thickly randomize_lawn plants trees, kept with the lawn so that the next call goes on from it. |
| `landscape` | 0 if not given: which landscape randomize_lawn made last, 0 for none, kept so that the next call goes on from it. |
| `facing` | -1 to 359 (-1 if not given): the way its fall faces, in degrees round from x, -1 for none yet; randomize_lawn sets it and keeps it for the next call. |
| `edge` | 1 or 0 (1 if not given): its ground slopes down to the floor at its outline, so that raised ground meets the world on a bank and does not stand on a wall of soil; 0 keeps the ground at its height to the outline. |
| `slope` | 25 to 1000 (50 if not given): how steep that bank is, in cells down for every hundred across, so 50 is one in two, 100 is 45 degrees (the steepest a player walks up) and 1000 near vertical; the bank reaches in from the outline as far as the ground is high divided by the slope. |
| `rough` | 0 to 100 (40 if not given): how rough raised and dug ground is, breaking a hill's flanks into terraces of uneven steps with lumps and dips; level ground stays level. |
| `river` | 50 to 690 (150 if not given): how wide rivers and streams are, as a percentage of a base width that grows with the landscape's size past the 216 by 144 a landscape starts at (150 there is a stream of five cells of water); a stream from a raised pond widens at once, the rest at the next randomize_lawn. It is 150 at the least (a stream a stud across, so that its bed is whole plates): a smaller one given is set to 150, and get_workspace's `river_set_because` says what was asked and why. |
| `pond` | 50 to 1200 (150 if not given): how large the ponds randomize_lawn digs are, as a percentage of a base size that grows with the landscape's size past the 216 by 144 a landscape starts at. |
| `soft` | 1 or 0 (1 if not given): the plants randomize_lawn sets are written with their leaves, needles, petals and mushroom caps walked through, their trunks, stems (a mushroom's too) and stumps solid; changing it changes the plants it set that have not been changed since. |
| `climate` | `temperate` if not given: `temperate`, `autumn`, `desert`, `dry`, `meadow`, `mediterranean`, `tropical` or `winter`: which plants randomize_lawn grows and the ground's colours, one choice. Autumn, dry, meadow and winter grow the temperate plants, autumn's trees in autumn colours and winter's pines under snow with no flowers; winter freezes the pond. Tropical grows a jungle in layers: kapoks and palms, bananas, tree ferns and bamboo under them, dense ground plants, and lianas and orchids on the trunks. Changed by update_form, the ground takes the new climate's colours at once (sand for the desert, an olive green for the Mediterranean, a dark green for the tropics), whatever colours it had, unless `colour` is given in the same call; and a landscape randomize_lawn planted is planted again with the new climate's plants on the same ground, from its last seed (the plants it set and nobody changed are replaced, the rest stay; they are built behind the window, see get_jobs). |
| `bushes` | 0 to 100 (50 if not given): how thickly randomize_lawn plants bushes. |
| `flowers` | 0 to 100 (50 if not given): how thickly randomize_lawn plants flowers. |
| `fungi` | 0 to 100 (50 if not given): how thickly randomize_lawn grows fungi. |
| `island` | 1 or 0 (0 if not given): a floating island, a rocky underside of lumps, ridges and hanging tips in place of the slope at its edge, which floats on purpose and is not brought down to the ground. |
| `protrude` | 10 to 150 (50 if not given): how far that underside hangs, as a percentage of the island's narrower width. |
| `depth` | 4 to 160 (24 if not given): how deep the ground may be dug, which caps how far the landscape grows outward when lowered (no further than depth over the slope); dug deeper, the ground stops at it, and get_workspace's `depth_held_because` says so. |
| `curvy` | 0 to 100 (50 if not given): how curvy the edge is, straight between the points with square corners at 0, rounded towards the smooth curve the points pull towards by 30, which passes inside the corners, and wobbling up to 6 in and out past it, by the seed; get_workspace's `landscape_edge` gives where the edge is at each point. |
| `shore` | 0 to 45 (5 if not given): how wide the sand is round ponds and streams, in cells from the water; it rises gently from the water, so a steep bank ends it sooner. It is whole studs (multiples of 5) to the nearest: another width given is set to that, and get_workspace's `shore_set_because` says what was asked and why. |
| `river_depth` | 0 to 80 (0 if not given, 10 for a lawn the editor starts): how deep rivers and streams are in their middles, in cells (a player is 25 tall), with banks under the water as steep as that needs; 0 leaves the water as deep as the ground was dug. Narrow water is a river's, and a stream's from a raised pond. randomize_lawn picks one. No deeper than `depth` less `water` and 2 (the soil's top over the ground): a deeper one given is set to that, and get_workspace's `water_depth_held_because` says what was asked and why. |
| `pond_depth` | 0 to 80 (0 if not given, 16 for a lawn the editor starts): how deep ponds are in their middles, in cells (a player is 25 tall), with banks under the water steep enough to reach it six cells from the shore (a pond too small is as deep as that reaches); 0 leaves the water as deep as the ground was dug. randomize_lawn picks one. No deeper than `depth` less `water` and 2: a deeper one given is set to that, and get_workspace's `water_depth_held_because` says what was asked and why. |
| `coverage` | 0 to 100 (30 if not given): how much of the level grass has tufts of blades standing on its plates, 0 for bare plates to 100 for a tuft everywhere one can stand. |
| `cover` | 0 to 100 (30 if not given): how much of the ground randomize_lawn covers with tufts of grass: each call sets `coverage` to about this, up to ten either way (0 and 100 exactly). |
| `separation` | 0 to 100 (0 if not given, 40 for a lawn the editor starts): how far apart a floating island's hanging points are pulled: higher sets each as far from the others as the island lets it, narrower, with shallower rock between them. |
| `tips` | 0 to 12 (0 if not given, 3 for a lawn the editor starts): how many hanging points a floating island's underside has, 0 for one to three by the seed. |
| `area` | 25 to 400 (100 if not given): the whole landscape's size, as a percentage of the size it was laid out at: a change moves its points and its pulls out from their middle (or in) by as much and scales each pull's range with them, keeping its shape and leaving heights alone. add_form takes the points given as 100. |
| `fall` | 4 to 125 (25 if not given): how far a waterfall off a floating island's edge falls past the island's lowest rock before it is spray, in cells. |
| `relief` | 0 to 400 (100 if not given): how high randomize_lawn's terrain of hills, ridges and valleys stands, as a percentage of a height that grows with the landscape's size (100 is about 26 cells on 216 by 144 and 103 on 1000 by 800; its largest hills are about half the landscape across); 0 is level ground. |
| `tree_height_min`, `tree_height_max` | 20 to 250 each (34 and 130 if not given): the least and the most tall randomize_lawn's trees are, in cells, whatever their kind (a player is 25 tall): each tree is between them by its age, a small landscape's stopping short of the most, in scale with it, and a kapok in the top third. The least is no more than the most: two given the other way round are taken as the range between them. |
| `trunk_min`, `trunk_max` | 70 to 150 each (70 and 150 if not given): the least and the most of randomize_lawn's trees' trunk widths, as a percentage of what is usual for the kind and height (each plant's `girth`): young trees near the least, old ones near the most. |
| `lean_min`, `lean_max` | 0 to 100 each (40 and 100 if not given): the least and the most randomize_lawn's palms lean, as their `bend`: 0 upright, 100 a coconut palm leaning some 40 degrees from its foot to its crown; those on a slope or by water lean the more within it. |
| `ivy_min`, `ivy_max` | 0 to 100 each (10 and 100 if not given): the least and the most the ivy randomize_lawn grows on its trees has grown, as each plant's ivy growth (`growth`): young trees near the least, old ones near the most. |
| `vines_min`, `vines_max` | 0 to 100 each (30 and 85 if not given): the least and the most long the vines randomize_lawn grows on its kapoks are, as each plant's vine length (`growth`): young trees near the least, old ones near the most. |
<!-- end of rows -->

The kind `flower` is a single flower head with no plant under it, and
`bloom` says the rest about it. `bloom` names the flower first: `rose`,
`waterlily` or `gerbera`. Whatever follows replaces the usual settings
in order: the tilt (0 to 90 degrees from facing straight up), the turn
(0 to 359 degrees about the upright, 0 towards +x), and 1 or 0 for a
short stem and for fallen petals beside it. For this kind the `tree`
setting's fullness is how many petals, its bend is how open the bloom is
(0 a closed bud, 100 full blown) and its extras are the sepals.
`"tree": "flower"` alone is a red rose 60% open, facing up, 48
microbricks across when full blown. Adding `"bloom": "rose,60,45,1,1"`
tips it 60 degrees over towards the diagonal, on a stem, with petals
beside it. The two settings are kept apart so that a tilt is the second
value of `bloom` and not the fourteenth of `tree`, after a pine's
decorations. A bloom is 3,000 to 7,000 bricks.

Phase 8's kinds (2026-11-18) take the same values, each meaning what
the Plant form's panel names it (see
[features.md](features.md#plants)): a saguaro's count is its arms, a
barrel's its ribs, a fungus's how many grow together, a bracket's its
shelves, a vine's its stems. A fungus is one alone at a count of 1 and
otherwise a troop that spreads wider than its `radius` if it must, so no
two caps touch; each mushroom's stage is its own, and the fly agaric's
and porcini's bend is not read. Three settings of a few kinds are lines of their
own, written in a save only for a kind that has them, so a save of any
other plant reads as it did: `trunk` for a yucca or aloe and `vine` for
a vine. `{"tree": "aloe", "trunk":
80}` is a quiver tree; `{"tree": "flyagaric,1,30,12"}` a
troop of twelve; `{"tree": "vine", "vine": "post"}` a vine round a
post. A word that is no group or way of climbing is refused, naming
those there are, as is a kind that is not one. A daisy, daffodil, tulip, peony, petunia or bed sent a
`rise` under 20, or a sunflower under 32, is built as small flowers, as
the user builds them.

The plants in pots are four kinds of `tree`, the Plant form's Potted
category: `potted` (a plant in a pot), `basket` (a hanging basket),
`windowbox` and `trellis` (a trellis in a planter with a climber). They
were kinds of furniture until 2026-11-18, and `furniture = potted` (or
`basket`, `windowbox`, `trellis`) is refused with where they went. Each
fills a box standing on its one point: `radius` is half its depth,
`stretch` `[w, 1, 1]` makes it `w` times as wide as deep, and `rise` is its
height. It builds the same bricks it did as furniture in the same box,
but for a hanging basket in a box wider than deep, whose bowl is now as
wide each way as its box (an oval) where it was as wide as the narrower
side, and for the plant in it, which keeps within its container's
footprint (the pot, the bowl, or its own length of a window box's
trough) and reaches no more than 2 microbricks past it, where it had the
whole box (both 2026-11-19).
Its `pot` setting holds what the furniture's own values held:

| Value | Meaning |
|---|---|
| `shape` | 0 for the seed's; 1 terracotta, 2 glazed, 3 a square planter, 4 a tall planter |
| `plant` | 0 for the seed's; 1 yucca, 2 boxwood, 3 hydrangea, 4 peonies, 5 tulips, 6 daffodils, 7 daisies, 8 petunias, 9 cypress, 10 palm, 11 cherry; -1 for none, an empty pot |
| `height` | the pot's height in tenths of the whole, 0 for the usual three tenths |
| `lattice` | a trellis's lattice: 0 for the seed's; 1 square, 2 diamond, 3 arched |
| `slats` | a trellis's microbricks between slats, 0 for about a seventh of its width |
| `climber` | 0 for the seed's; 1 ivy, 2 clematis, 3 rose, 4 wisteria, 5 none |
| `cover` | how much of a trellis its climber covers, 0 to 100 |

The panel's **Size** slider and a trellis's **Another**, which rewrite
these settings, are the panel's alone: a client sends the values they
come to. To make a plant twice the size, send its `rise` and `radius`
doubled (a hedge's or reeds' `points` twice as far from their middle one,
a trellis's `slats` doubled); counts and percentages stay as they are.

`tube` true lets the leaves be walked through in the game. A potted
plant is 200 to 600 bricks and builds in about 30 ms; a window box of
four plants takes about 0.3 s.

`furniture` names the kind first. Seven values follow the bookcase's ten:

| Value | Meaning |
|---|---|
| `count` | a number of the kind's own, 0 for as many as its size has room for: a cupboard's doors, a chest's drawers, a sofa's seats, a desk's drawers, a chandelier's arms in its lowest tier (or a basket's candles); a staircase's riser in microbricks, 0 for 2 |
| `choice` | a choice of the kind's own, 0 for the seed's: a table's legs (1 square, 2 tapered, 3 turned, 4 trestle, 5 pedestal, 6 round; a coffee table's are round when 0), a bar stool's base (1 pedestal, 2 legs), a chair's or bench's back (1 slats, 2 ladder, 3 panel, 4 spindles), a sofa's arms (1 square, 2 rolled), a cupboard's handles (1 knobs, 2 bars, 3 none), a lamp's shade (1 drum, 2 cone, 3 globe), a bed's bed's design (1 panel, 2 slats, 3 rails headboards; 4 platform, 5 upholstered, 6 sleigh, 7 metal frame), a painting's subject (1 sunset, 2 landscape, 3 abstract), what a sitter wears (1 nothing, 2 glasses, 3 a hat, 4 a beard), a chandelier's design (1 Georgian, 2 Maria Theresa, 3 Basket, 4 Gasolier), a four-poster's (1 Elizabethan, 2 full tester, 3 half tester, 4 canopy, 5 modern), a Tiffany lamp's shade (1 cone, 2 dome, 3 irregular), a staircase's shape (1 straight, 2 dog-leg, 3 L-shaped, 4 spiral; a new staircase starts at 1) |
| `second` | a second choice, 0 for the seed's: a table's top (1 rectangular, 2 round), a seat (1 bare, 2 cushion), what a sofa stands on (1 legs, 2 a skirt), what a cupboard stands on (1 a plinth, 2 feet), a bed's pillows (1 or 2), a four-poster's posts (1 turned, 2 reeded, 3 plain), a Tiffany lamp's glass (1 geometric, 2 dragonfly, 3 wisteria) |
| `extra` | 1 or 0: a dining table's stretchers, a coffee table's shelf, a side table's drawer, a desk's second pedestal, a chair's arms, a bench's or a bar stool's back, a cupboard's drawer row, a chest's two small top drawers, a bed's footboard, a picture's mount, a four-poster's curtains, a staircase's balusters, hand rail and newels |
| `shine` | 1 or 0: whether a lamp's lights carry a real light in the game as well as glowing: one to a lamp, up to three in a Tiffany lamp, and in a chandelier 8, 16 or 24 by its size, spread evenly over its flames |
| `span` | a width of the kind's parts in microbricks, 4 to 120, 32 if not given: a bench's cushions. As many whole cushions as fit lie along the seat, a seam of one microbrick between each two, the leftover shared between the ends; so the usual bench (34 long) has one and a bench twice as long two. Wider than the seat, one cushion the seat's length |
| `bevel` | 1 or 0: a bench's cushions bevelled round their top edge with ramps and corner pieces, or flat |

The kinds are `bookcase`, `cupboard`, `drawers`, `dining`, `coffee`,
`side`, `desk`, `chair`, `bench`, `barstool`, `sofa`, `lamp`, `chandelier`, `sconce`, `bed`,
`painting`, `portrait`, `fourposter`, `tiffany` and `staircase`. A
low, long cupboard is a sideboard, a coffee table's top a pane of glass
in a wooden frame on round legs, a bar stool a round seat on a pole or four round legs (its usual size 10 by 10 by 19), a sofa with one seat an armchair, a lamp 24 microbricks tall or more a
standard lamp, and a chandelier under 10 across a single shade on a rod.
A chandelier's glass is the game's glass, which a player walks through,
and a Tiffany lamp's glass is glass by its colours' alpha. A staircase
climbs its box's height, less 12 for its rail if it has one, and a
spiral's turn follows from that rise and its riser. A
bookcase takes no notice of the seven values after its ten. The other
kinds take no notice of the bookcase's values but `seed`. A style word, which
furniture once had in the eleventh place, is refused.

Pieces of one `seed` are a set: they share their legs, their weight,
their woods and the colours they start in. To furnish a room, give every
piece the same seed. A piece added with no `radius` or `stretch` is its
kind's usual size (a dining table 44 by 24 by 19, a chair 11 by 11 by
23), and with no `colour` it comes in the colours its seed picks. A
chandelier hangs from the top of its box, and a sconce and a picture are
against its high y side. For example, this call adds a chair
of seed 4, with arms:

```json
{
  "name": "add_form",
  "arguments": {
    "settings": { "form": "furniture", "furniture": ["chair", 4, 2, 0, 11, 34, 3, 1, 1, 85, 0, 0, 0, 1, 1] }
  }
}
```

For a bookcase, whatever follows the kind replaces its usual settings in order:

| Value | Meaning |
|---|---|
| `seed` | any whole number, each a different arrangement of books |
| `board` | how thick the boards are, 1 to 8 (usually 2) |
| `shelves` | how many shelves stand between the bottom and the top, 1 to 60, or 0 for as many as the height has room for at `spacing` |
| `spacing` | the clear height wanted between shelves, 3 to 200 (usually 11) |
| `bay` | the widest an opening may be before an upright divides it, 4 to 400 (usually 34), or 0 for no uprights |
| `plinth` | how far the bottom board is lifted off the floor, 0 to 20 (usually 3) |
| `back` | 1 for a back panel, 0 for none |
| `moulding` | 1 for a cornice and a skirting of sloped bricks, 0 for none |
| `books` | how full the shelves are, 0 to 100 (usually 85) |

A bookcase fills the box that a cube of the same `radius` and `stretch`
would fill, and its one point is the middle of that box. Its front is on
the low y side, and `turned` faces it another way. Added with no `radius`
or `stretch` it is 36 microbricks wide, 10 deep and 60 tall, and added
with no `points` it stands on the floor. It comes in its own eight colours
with the mode `pattern`: the wood, the back panel, and six that the books
share. A value out of range is brought within it, and a name that is no
kind of furniture is refused. For example, this call adds a bookcase 80
wide, 10 deep and 60 tall with five shelves in one span, packed with
books:

```json
{
  "name": "add_form",
  "arguments": {
    "settings": { "form": "furniture", "radius": 5, "stretch": [8, 1, 6], "points": [[0, 0, 30]], "furniture": ["bookcase", 4, 2, 5, 11, 0, 3, 1, 1, 100] }
  }
}
```

A bookcase has no discrepancy and answers at once. `thick`, `depth`,
`fill`, `tube`, `rise`, `mirror`, `pulls`, `mosaic` and `stones`
do nothing to it, and it is joined to other forms by cutting alone.

`mosaic` takes five values, and for bricks and cobblestone eight more may
follow. A form has `mosaic` or `stones`, and if both are given the stones
are laid.

<!-- rows of mosaic -->
| Value | Meaning |
|---|---|
| `style` | `medallions` if not given: `medallions` (ringed figures repeated over the floor), `rug` (a Persian carpet: nested borders, a lobed medallion with pendants, corner pieces, scrolling stems with flowers; it wants a rectangle 100 or more across to show its detail), both mirror-symmetric and set out from the middle of the floor; `planks` (a floor of boards); `bricks` (courses of bricks, every one a rectangle); or `cobblestone` (stones of any shape fitted together). |
| `size` | 1 to 8 (2 if not given): how large the boards, bricks or cobbles are (2 is usual). |
| `bevel` | 1 or 0 (0 if not given): 1 to slope the outer microbrick of every brick down to its edge on every flat face of the form (a box's six, a slab's top and bottom where it is 3 or more deep), or to groove planks of size 3 or more (each row of boards one microbrick proud of the next), in a form 2 or more deep, and 0 for flat, which it is for every other style. |
| `border` | 0 to 6 (0 if not given): how many microbricks of plain border. |
| `seed` | 0 if not given, 1 for a mosaic the editor starts: any whole number, each a different pattern. |
| `mortar` | 1 or 0 (1 if not given): for bricks and cobblestone, 1 for a microbrick of mortar between pieces and 0 for none. |
| `stagger` | 0 to 100 (50 if not given): for bricks of one length (both staggers below set to 0), how far each course is moved along from the one before, in hundredths of a brick (50 is the usual bond, 0 stacks them). |
| `upright` | 1 or 0 (0 if not given): for bricks, 1 for courses running up the floor and 0 for across. |
| `uneven_along`, `uneven_across` | 0 to 100 each (0 and 0 if not given): for cobblestone, how unlike one another the cobbles are along the rows and across them; give it about 60 and 60, since cobbles all alike are a grid of squares. |
| `sunk` | 1 or 0 (0 if not given): 1 to lay the mortar of cobblestone or bricks one microbrick below them (on bricks in place of a bevel), in a form 2 or more deep, and 0 for flat. |
| `horizontal_stagger` | 1 or 0 (1 if not given): for bricks, 1 for bricks of many lengths whose upright joints never line up from one course to the next, and 0 for bricks of one length laid by `stagger`. |
| `vertical_stagger` | 1 or 0 (0 if not given): for bricks, 1 for bricks of several heights whose sides never start and end where those of the brick beside them do, so that no line between courses runs on, and 0 for level courses. |
<!-- end of rows -->

Cobblestone wants about 60
for both `uneven` values, because cobbles all alike are a grid of squares.

A tile pattern colours a form and does not reshape it. It is laid through
a flat form, on the flat part of a form that is not flat all over, on all
six faces of a cube (solid, or hollow and closed all round) over a core,
and on the sides of another form 6 microbricks or more through. Bricks
are laid on flat faces only: on a sphere, a pyramid, a revolve, an
imported form or a round tube they are taken off, `mosaic` is set to
`none`, and `get_workspace` gives the reason as `texture_set_because`.

For example, this call lays a floor of bevelled bricks all of one length
in a half-brick bond, 80 microbricks by 60 and 4 deep. The cube's
`radius` is half its longest side and `stretch` scales the other two, and
the bevel needs a depth of 2 or more. The last two values turn both
staggers off.

```json
{
  "name": "add_form",
  "arguments": {
    "settings": { "form": "cube", "radius": 40, "stretch": [1, 0.75, 0.05], "mosaic": ["bricks", 2, 1, 0, 3, 1, 50, 0, 0, 0, 0, 0, 0] }
  }
}
```

A rug wants a rectangle 100 microbricks or more across to show its detail.

`rotunda` is `[elongate, roof]`, or the same as text with commas, of
which any left out from the end keep their usual values. A sphere reads
`elongate`: `vault` keeps a sphere stretched longer than round round,
with whole cells of straight wall or barrel in its middle, so that a dome
raised taller than it is wide is upright walls under a dome (a rotunda)
and one stretched longer one way is a vault with domed ends; with glass,
greenhouses. A filled circle with glass lying flat (`plane` 2) and deeper than 3 (more than 1.5
times the depth a circle starts at, 2) is a round greenhouse, upright
glass walls round it its depth tall, under the roof `roof` names. Saved
only for a sphere or a circle, and only where it is not the usual.

<!-- rows of rotunda -->
| Value | Meaning |
|---|---|
| `elongate` | `stretch` if not given: `stretch` (the usual: stretched longer than round, a sphere is scaled into an ellipsoid) or `vault` (kept round with a straight part in the middle: taller, upright walls under a dome, a rotunda; longer one way, a barrel vault with domed ends), for a sphere. |
| `roof` | `dome` if not given: a round greenhouse's roof, `dome`, `cone` (each as tall as the radius over the walls) or `flat`: a filled circle with glass lying flat (plane 2) and deeper than 3 is a greenhouse with upright glass walls its depth tall. |
<!-- end of rows -->

`pillar` says which pillar a `pillar` form is, as `[order, square,
fluted, base, composite, pedestal, entablature, shafts, count, spacing]` or the same as text with commas, of which only the order is
needed. Its point is the middle of its foot, `radius` half its lower
diameter, and `rise` the column's height from the foot of its base to the
top of its capital, left out for the order's own.

<!-- rows of pillar -->
| Value | Meaning |
|---|---|
| `order` | `tuscan` if not given: `pier` (a plain post), `tuscan`, `doric` (Greek, no base), `ionic`, `corinthian`, `clustered` (Gothic shafts round a core) or `cushion` (Romanesque). |
| `square` | 1 or 0 (0 if not given): 1 makes the shaft square, the order's pilaster (pier, tuscan, doric, ionic and corinthian only). |
| `fluted` | 1 or 0 (1 if not given): 1 cuts flutes in a doric, ionic or corinthian shaft, from 16 across. |
| `base` | 1 or 0 (0 if not given): 1 stands a doric column on a base, 8 diameters tall. |
| `composite` | 1 or 0 (0 if not given): 1 gives a corinthian capital Ionic scrolls over its leaves. |
| `pedestal` | 1 or 0 (0 if not given): 1 stands it on a pedestal a third of the column's height. |
| `entablature` | 1 or 0 (0 if not given): 1 lays architrave, frieze and cornice a quarter of its height over it, one beam across a whole row. |
| `shafts` | 4 to 8 (4 if not given): a clustered pier's shafts round its core, 4 or 8 (8 from 24 across). |
| `count` | 1 to 16 (1 if not given): how many pillars stand in a row along x, the row's middle at the point. |
| `spacing` | 0.5 to 6 (2.25 if not given): the clear space between two of them, in diameters (2.25 is Vitruvius's). |
<!-- end of rows -->

```json
{
  "name": "add_form",
  "arguments": {
    "settings": { "form": "pillar", "radius": 12, "pillar": ["doric", 0, 1, 0, 0, 0, 1, 4, 4, 1.5] }
  }
}
```

A pillar too thin for its order is set to the simpler order it is built
as (Ionic and Corinthian need 12 across, a cushion 8, and anything under 6
is a pier), and the workspace says why in `order_set_because`. An arch's
column is set the same way.

`legs` stands an arch on a pier under each foot, as `[ground, impost,
plinth, column]`; `none` takes them away. The piers reach the floor the
editor draws, under the other forms or at 0, whatever `ground` is given:
the editor sets it, and `get_workspace` tells it back. To stand the arch higher on longer piers, or lower,
`set_pillar_height` moves it so that its feet are that high above the floor,
which `get_workspace` gives as `pillar_height`. `impost` 1 is a
ledge where the arch springs; `plinth` is how tall a block under each
pier is, 0 for none; `column` is `none` for a plain pier, part of the
arch's own outline that its pattern and glass run down, or an order of
`pillar`, which needs the arch 6 thick and deep; a deep arch stands on a
row of them through its depth, one at each corner and more evenly between
as the depth grows. An arch whose feet are at
different heights, or on a grid tilted off level, stands on none. One
built as a round tube stands on its tube carried straight down, with no
plinth, impost or column: any asked for are set to none and
`order_set_because` says why. With `fill`, an arch on legs fills down to
the floor; glazed, it is an arched window, which stands on columns too,
glazed down between them; a filled arch without glass, and a hedge, take
no column, and one asked for is set to `none` with the reason in
`order_set_because`. A glazed arch on plain piers is a greenhouse with
glazed walls (see [features.md](features.md#an-arch-on-legs)).

`glass` glazes a sphere, an arch, a cube, a circle or a spline lying flat
in one plane: panes of the game's glass held in a frame, built as each kind of building is glazed (see
[features.md](features.md#glass)). A sphere, whole or cut to a dome or a
segment, becomes a geodesic dome. An arch becomes a greenhouse, with ribs
along its curve and purlins along its depth. A cube becomes a hollow
glass box whatever its `fill`, each of its six faces a window grid of its
own, or one window through its shortest length where it is too thin for
that. A circle becomes a round window, with a rim, a boss, rings and
spokes. A spline's band becomes a greenhouse along it, as an arch's does,
and its filled outline a window of that outline, a rim with posts and
rails across; a spline whose points do not lie in one plane along the
grid, or a round tube, cannot be glazed, its glass is taken off, and the
workspace says why as `glass_set_because`. A circle not filled, a ring,
takes no glass: its `fill` is set to true, and `glass_set_because` says
so. Every other form takes no notice of it, and on these it takes the
place of `mosaic`, `stones` and `hedge`. When several fallbacks apply,
`glass_set_because` says each.

The bars are of two kinds. Posts are the upright ones, so a pane's width
is the space between two posts; rails are the ones across, so its height
is the space between two rails.

<!-- rows of glass -->
| Value | Meaning |
|---|---|
| `width` | 6 to 64 (16 if not given): about how wide each pane is between the posts, in microbricks: along a box's length and breadth, an arch's depth, across a dome's panes and round a circle's rings; the panes along a face, a band or a dome are made alike and as near the asked size as a whole number of them allows. |
| `height` | 6 to 64 (16 if not given): about how tall each pane is between the rails: up a box's walls, along an arch's curve, from ring to ring of a circle. |
| `post` | 1 to 4 (2 if not given): how wide the upright bars are: a box's posts, an arch's ribs, a dome's bars, a circle's spokes; a bar at an angle to the grid is 2 at the least, and a circle's spokes along its axes are a whole number of cells wide (odd about a cell's middle). |
| `rail` | 1 to 4 (2 if not given): how wide the bars across are: a box's rails, an arch's purlins, a dome's rim, a circle's rings and rim. |
| `corners` | 3 to 8 (6 if not given): read for a sphere only, the most corners a dome's windows have: 3 (triangles), 5 (pentagons, the dodecahedron), 6 (hexagons with twelve pentagons among them) or 8 (octagons with small squares between them); 4 and 7 are refused. |
| `frame` | `blocks` if not given: `blocks`, the form's own microbricks, each cell whole frame or whole glass (a sphere is cubes alone, and an arch's curved faces and a circle's outline keep ramps and wedges), or `poles`, poles on grids at the bars' angles, designed and not yet built: set to `blocks`, and `glass_set_because` says why. |
| `floor` | 1 or 0 (0 if not given): read for a glass box only: 1 makes its bottom face solid frame, to stand on; 0 glazes all six faces. |
| `kind` | `plain` if not given: `plain`, all of the above, or `stained`: pieces of many colours with lead round each piece, in the same frame and outline as plain glass, cell for cell. |
| `subject` | `any` if not given: drawn by rule: `any`, the cathedral rose or coloured pieces as the seed chooses where there is room for a picture and coloured pieces where not; `cathedral`, a great rose window's tracery drawn by compass and rule, its structure chosen by the seed (8 to 24 spokes; a foiled, rosette or wheel medallion; wheel or petal lights with round, pointed, trefoil or twin heads; a second ring of lights or roundels; glass, roundels or trefoils in the spandrels; a rim of roundels touching, roundels on glass or an arcade, their foils of 3 to 6 lobes), any two seeds of a block of 16 differing in at least two of these; exactly symmetric, coloured by symmetry, its lead laid in ramps in front of the glass; more of it as the window grows; on a filled arch over lancets or alone as `window` says; `geometric`, coloured pieces laid out as `pattern` says; `grisaille`, white quarries with ornament leaded over them, laid out anew by each seed (borders of pearls and fillets, a central figure, lattices, scrolls of leaves, coloured bosses); `rose`, the original rose flower drawn by rule (petals about a gold middle, a band of medallions, in a tall window over a stem and leaves) in its own colours; a picture of your own is the `canvas` setting, not a subject. |
| `piece` | 4 to 32 (8 if not given): about how large a piece of stained glass is, in microbricks. |
| `lead` | 1 to 3 (1 if not given): how wide the lead is (across a greenhouse's curve at least 2). |
| `colours` | 2 to 8 (6 if not given): how many of the stained colours coloured pieces are drawn from (a picture colours its parts by what they are). |
| `border` | 0 to 8 (2 if not given): how wide a picture's border of pieces is. |
| `seed` | 1 if not given: which pattern or picture. |
| `pattern` | `random` if not given: `random`, each piece its own colour, or `striped`, stripes a `piece` wide with lead between, their colours in an order drawn from the seed that uses every colour and never puts one colour on two stripes side by side (on a sphere or a dome its panes in rings by height); where `subject` is `any`, a greenhouse or a spline's band is striped and every other form random, and the workspace tells the pattern drawn as `glass_pattern_used`. |
| `direction` | `along` if not given: which way stripes run: `along` or `across` a band's curve, or on a flat window `along` upright, `across` level or `diagonal` at 45 degrees (its slant from the seed); a band asked for `diagonal` is striped `along`, and `glass_set_because` says why. |
| `window` | `lancets` if not given: read for a filled arch glazed in `cathedral`: `lancets`, Gothic tracery (the arch split in two and again, a roundel over each two, the rose in the first, pointed lancets the last, no transom), or `rose`, the rose alone on glazed ground; a tall arch only (more than 2.2 half widths tall) has room for lancets. |
| `lower_arches` | 0 to 100 (60 if not given): read for a filled arch glazed in `cathedral` with `lancets` and tall enough for them: how high the two arches under the rose stand, in percent; 100 springs them where the arch does, leaving the rose a third of the arch's half width on a round head, and lower pushes them down to give the rose room, until at 0 the rose is as wide as the arch (its middle on the arch's springing) and is planned with the detail a rose alone of that size has; in a short window the lancets under it may then spring below the sill, which cuts them; the smaller arches further down keep their own proportions. |
| `transparency` | 0 to 10 (5 if not given): how see-through every pane of plain or stained glass is, in the game's steps of glass: 0 glass not seen through, 10 wholly clear; it sets the alpha every pane is drawn and written with, over each colour's own alpha, and the lead and frame stay opaque; a change of it builds nothing. |
<!-- end of rows -->

A value left out is as its row says, so a line that stops at the floor
is plain glass.

Stained glass shows a picture on a flat face at least 24 microbricks
across in its shorter direction: a filled circle, a filled arch, a
spline's filled outline, each face of a glass box (each its own). A
smaller face is coloured pieces: a round window's rings and spokes, a
box's square quarries, a grid of quarries in an arched window or an
outline. A greenhouse or a spline's band has pieces three times as long
round its curve as along its depth, so that the curve stays smooth, and
a sphere or a dome keeps its plain geodesic frame with each pane one
colour (there the first five values still lay the frame, and `piece`,
`lead` and `border` are not read). A picture asked for where none can be
drawn is set to `geometric`, and the workspace says what was built and
why as `glass_set_because`; it tells the subject drawn as
`glass_subject_used`. A `grisaille` on a small round window has no
room for its scroll, and `detail_held_because` says so and from what
size across it has it. A `cathedral` rose too large for its window
says so in plain words with the control to set and its value, the radius
worked out by measuring the window as the rose is planned: on a round
window 101 across with `seed` 1, "This window is too small for the whole cathedral rose,
so some of its smallest details are left out. Set Radius to 144 or more to
have them all." (a box names two of its `Size along` lengths, an arch or a
spline the size to drag its dots to). The parts left out are listed in the
panel line's tooltip, not the note. A picture's parts are coloured in the
shares measured on real windows and cut into pieces as real glass is, about
`piece` across and twice that along the drawing, lead between every two. A band (a greenhouse, a curved wall) made stained
with no `subject` given starts `geometric`, `striped` and `along`, as the
panel starts one. Stained glass comes in its own colours, the lead
then eight glasses (a blue, a red, a green, a gold, a pale glass, a
violet, a deep blue and a leaf green) at an alpha of `66`, which a change
of `kind` brings as a change of texture does unless `colour` is given.

How see-through the panes are is not a value of `glass` but the alpha of
the glass colour, the second: glass comes in colours whose panes are
`33`, eight tenths clear, and `"colours": ["#3d3d40", "#eae0d6cc"]` makes
them nearly opaque. A `glass` whose sixth value is a number, as it was
when the sixth was the transparency, is refused.

A dome's windows step down to fewer corners as it gets smaller: wherever
its smallest window, at the fewest windows its tiling can have, would be
under 6 microbricks across between its bars, it takes the next tiling
down, 8, 6, 5, 3. With posts of 2 that is 8 corners from a radius of
21.3, 6 from 14.5, 5 from 7.2, and triangles below. The workspace tells
each glazed dome's number as `glass_corners_used`.

A bar that runs at an
angle to the grid (a dome's bars, an arch's purlins, a circle's rings and
spokes) is 2 at the least, since one cell wide it breaks into cells that
touch only at their corners. A circle's spokes along the axes of its face
are a whole number of cells wide: odd about a cell's middle and even about
a lattice point, a width that is not being made one wider.

The frame is the form's whole wall, `thick` through, and the pane is a
sheet at the middle of the wall: 2 microbricks thick on a sphere or an
arch, and 1 or 2 on a box or a circle, so that it is always at the
middle. Give `thick` 4 on a sphere or an arch for a frame that stands
proud of the glass on both faces. A circle is built at least 3 deep
whatever its `depth`, a box glazed as one window at least 3 through (a
box 1 or 2 through grows a cell on each face), and each wall of a glass
box at least 3 thick whatever its `thick`, so that the pane is set into
the frame on both faces. A sphere's wall is a shell `thick` through even
with `fill` true, and a glazed cube is hollow even with `fill` true. A
cube is a glass box when every side is longer than twice its wall, the
wall being `thick` held to 3, so that two walls fit back to back with a
gap between them; otherwise it is one window. With walls of 3, a box 20
by 7 by 16 is a glass box and one 20 by 6 by 16 a window. Each face of a
glass box has its own frame, bars and panes, the panes set into the
middle of the wall's depth, and the inside is empty. Each cell is frame or glass by where its middle lies, so a bar's
sides are steps of whole cells. A glazed sphere is whole cubes alone,
with no ramps or wedges on its curved faces; an arch's curved faces and a
circle's outline keep their ramps and wedges.

Glass is laid at single microbricks only, because its bars are one or two
microbricks wide and in larger bricks there would be no bars; a glazed
form over `most_cells_in_one_form` is refused, not built in larger
bricks. A dome of radius 30 is about 2,600 bricks and one of radius 60 about 10,700, each built in under
a tenth of a second. The smallest domes are a few triangles, and always
have a frame. A filled or round-tube arch, a round-tube circle and a cube with
points added to it are built plain.

For example, this call adds a greenhouse 60 microbricks across and 120
deep, with panes 30 along its depth and 20 along its curve, ribs 3 wide
and purlins 2:

```json
{
  "name": "add_form",
  "arguments": {
    "settings": { "form": "arch round", "points": [[-29.5, 0.5, 0.5], [29.5, 0.5, 0.5]], "thick": 4, "depth": 120, "glass": [30, 20, 3, 2, 6, "blocks"] }
  }
}
```

`canvas` lays a picture on a form's flat faces in bricks, a cell a
microbrick (see [features.md](features.md#canvas)): each face of a box
whose opening inside its frame is at least 8 microbricks each way, and
always the faces across its shortest length; the two faces of a filled
arch, of a circle, or of a spline's filled outline lying flat in one
plane. Any other form, a sphere among them, takes no notice of it.
`none`, the default, lays no picture. Each face's picture lies 2
microbricks in from the face inside a frame, through the form's depth
held to 3 microbricks, and a Canvas takes the place of `glass`, `mosaic`,
`stones` and `hedge`. Its `style` is `pixels`, square blocks each the
picture's mean colour over it, or `geometrize`, the picture redrawn as
flat-colour shapes (of the kinds `shapes` names) and laid as patches cut
on the slant; `block` sets the size of Pixels' blocks in microbricks,
and `detail` the number of Geometrize's shapes for the face's size. A
ring (a circle
not filled) has its `fill` set to true; an unfilled arch or spline, a
round tube or a hedge has its `canvas` set to `none`, the picture kept
with the form; the workspace says which, and what to set, as
`canvas_set_because`.

<!-- rows of canvas -->
| Value | Meaning |
|---|---|
| `detail` | 0 to 20 (12 if not given): read for `geometrize` only: how many flat-colour shapes the picture is fitted with, for the face's size: 20 * 1.25^detail shapes for each 100 microbricks of the face's width (the root of its area; about 290 at 12 on a face 100 across, about 100 at 34 across), at least 8 and at most 5000. |
| `transparency` | 0 to 10 (0 if not given): how see-through the picture is: 0 opaque (plain bricks in the picture's colours), 1 to 10 the game's glass from barely see-through to wholly clear; the frame stays opaque, and changing Transparency builds nothing. |
| `per_face` | 1 or 0 (0 if not given): whether each flat face has its own picture (see get_workspace's canvas_picture faces, and open_canvas_image's and generate_canvas_picture's face); a face given none shows the form's picture. |
| `style` | `pixels` if not given: `pixels`, square blocks each the picture's mean colour over it (block sets their size), or `geometrize`, the picture fitted with flat-colour shapes (see shapes) laid as patches cut on the slant. |
| `shapes` | `rotated_rectangles_triangles` if not given: read for `geometrize` only: the shapes the picture is fitted with, `rotated_rectangles_triangles` (with thin bars for its lines from the 100th shape on), `triangles`, `rectangles`, `rotated_rectangles`, `ellipses`, `rotated_ellipses`, `circles` or `all` (the library's six). |
| `block` | 1 to 21 (1 if not given): read for `pixels` only: how wide each square block of one colour is, in microbricks (1, every microbrick its own colour, to 21); the blocks are centred on the face. |
<!-- end of rows -->

The picture is given by `generate_canvas_picture`, from a prompt, or by
`open_canvas_image`, from a PNG or JPG file, and is saved with the form.
With none yet the face is one off-white colour. With `per_face` set to
1, each face can be given a picture of its own: both tools take a `face`
(`front`, `back`, `left`, `right`, `top` or `bottom`), and a face given
none shows the form's picture. For the form being
edited, `canvas_picture` in `get_workspace` tells its `style`, `shapes`,
`detail`, `block`, `transparency` and `per_face`; its `faces`, each face that has
a canvas now with its `size`, whose picture it `shows` (`its own` or
`the form's`) and its own `picture`; the `picked_face` a picture goes
to; `kept_for_faces_gone`, the faces whose own pictures are kept while
the form is too small for them; its `prompt` and `seed`, its `picture` (its pixels, the
face it was made for, and for a generated one the prompt and seed it was
made from), what a generated picture `needs` at the face's size
(`nothing`, `extend` or `simpler`), `keeps_all_shapes_from`, the size
across from which the face keeps all the picture's shapes, and
`coarser_because`, the note with the size to set when the face is
smaller: "This face is 41 across; the picture keeps all its shapes from
107 across, so finer shapes and lines merge. Set Radius to 53 or more
for the full picture." A Canvas comes in its frame's colour and its
face's (mode `pattern`); each brick of a picture is its own colour from
the picture, and `transparency` sets how see-through those bricks are,
on screen and in the file written for the game; changing it builds
nothing.

For example, this call adds a circle of radius 40 standing upright,
facing Y, as a Canvas half see-through, in Pixels with every microbrick
its own colour (`block` not given, so 1):

```json
{
  "name": "add_form",
  "arguments": {
    "settings": { "form": "circle", "points": [[0.5, 0.5, 40.5]], "radius": 40, "depth": 3, "fill": true, "plane": 1, "canvas": [12, 5] }
  }
}
```

The same circle in Geometrize at Detail 12, opaque, with both faces
given one picture, is `"canvas": "12,0,0,geometrize,rotated_rectangles_triangles"`,
and in Pixels in blocks 4 microbricks wide `"canvas": "12,0,0,pixels,rotated_rectangles_triangles,4"`
(the values in the order of the rows above).

A pattern shows its colours only in the mode `pattern`. A form added with
a pattern and no `colour` comes in that pattern's own colours, as it does
from the panel, and so does a form given one by `update_form`. The
colours a form takes on becoming another form or being given another
texture are decided in one place for the panel and both tools
(`state::own_paint`): a plant, furniture, a maze or a mesh in its own;
glass (plain or stained, each its own), a Canvas, a hedge, stones or a mosaic in the texture's; and a form that stops being
one of these, still in their colours, in the plain colour. A paint takes up to 32 colours; a pattern has eight numbered parts at most (a hedge maze sixteen, with its footpath's) and shares them among the colours given.

A maze is the form `maze`, and its own settings are one line of text,
`maze`, as a plant's are `tree`: `kind,rings,divisions,grow,seed,entrance,floor,solution,hedge,path`,
of which only the kind (`theta` or `grid`) is needed. The form's `radius`
is from its middle to the middle of its outside wall, `thick` is the
walls' thickness and `rise` their height; left out they are 144, 5 (10
for hedge) and 30. A corridor with one wall is `radius` divided by `rings`. For example,
this call adds a maze of eight rings with a floor 2 thick, its way
through marked, and walls of brick in level courses:

```json
{
  "name": "add_form",
  "arguments": {
    "settings": { "form": "maze", "maze": "theta,8,4,0,3,270,2,1,0", "radius": 160, "mosaic": ["bricks", 2, 0, 0, 1, 1, 50, 0, 0, 0] }
  }
}
```

The ninth number of `maze` set to 1 makes the walls hedge, grown with the
`tree` setting's fullness, bend and berries. The tenth, on a hedge maze,
lays a footpath of separate stepping stones along the corridors between
the hedges: one flat layer a microbrick thick in the layer the hedges
stand in, on the floor if there is one, kept off the hedges' foot. With
the way through marked, the stones keep their colours and the strip is
laid on the ground in the gaps between them. A hedge maze comes in sixteen colours, the last eight for the
path's stones; given eight, the stones take the hedge's. A `mosaic` of `bricks`,
`cobblestone`, `planks` or `medallions` is wrapped along every wall; a
`rug` and `stones` are not laid on a maze. A maze added with no `colour`
comes in its walls' own colours: three for plain walls (floor, walls,
way through) and eight otherwise, the first being the floor and the last
the way through. A maze whose corridors would be under 3 microbricks
wide, or whose walls or hedge are more than may be built, is refused
with the reason and what to change.

Its values, in the order of the line:

<!-- rows of maze -->
| Value | Meaning |
|---|---|
| `kind` | `theta` if not given: `theta` (rings of corridors about a round room, the walls arcs and spokes) or `grid` (square cells about a square room). |
| `rings` | 2 to 40 (6 if not given): how many rings, the room in the middle counted as the first; a grid has that many cells from its middle to its edge. |
| `divisions` | 1 to 64 (4 if not given): how many cells the first ring of a theta maze is cut into. |
| `grow` | 0 to 8 (0 if not given): how the number of cells grows outwards in a theta maze, 0 doubling it wherever the cells would otherwise be over twice as wide as a corridor, and any other number doubling it every that many rings (2 is what the old brickmaze generator did). |
| `seed` | 1 if not given: any whole number, each a different maze. |
| `entrance` | 0 to 359 (270 if not given): where on the rim the way in is, in degrees round from the x axis. |
| `floor` | 0 to 8 (0 if not given): how thick a floor under the whole maze is, 0 for none. |
| `solution` | 1 or 0 (0 if not given): 1 lays a strip a microbrick high along the ground from the way in to the room. |
| `hedge` | 1 or 0 (0 if not given): 1 makes the walls hedge, grown as a `tree` form's hedge is, whose `tree` settings give its fullness, bend and extras (berries). |
| `path` | 1 or 0 (0 if not given): hedge only: 1 fills the corridors between the hedges with stepping stones, one flat layer a microbrick thick at the hedges' foot (on the floor if there is one) and under no hedge; with `solution` 1 the stones keep their colours and the strip is laid on the ground in the gaps between them. |
<!-- end of rows -->

A model from a file is the form `imported`, and its own settings are one
line of text, `import`: `name,up,fitter,loose,colours,smooth`, of which
only the name is needed. The name is one that `list_meshes` gives. A mesh
file gets into that list when you open it in the editor, by dropping it
on the window or pasting it with Ctrl+V, which copies it into the
editor's imports folder under a name made from its content. Claude
cannot open a file, and cannot name one anywhere else: a name is sixteen
hexadecimal digits and `.glb`, `.obj` or `.ply`, and anything else is
refused before a file is looked for. For example, this call builds a
mesh 80 microbricks along its longest side, with z as its up, in eight
of its own colours:

```json
{
  "name": "add_form",
  "arguments": {
    "settings": { "form": "imported", "import": "07d13976ad23fe22.glb,z,smoothed,0,8", "radius": 40 }
  }
}
```

`up` is `y`, `z` or `x`, and left out it is `y` for a `.glb` or `.obj`
file and `z` for a `.ply`. `fitter` is `smoothed`, `blocks` or `regions`. `loose`
leaves out pieces of the build smaller than that many microbricks that
touch no other piece, and 0 keeps everything. `colours` is how many
colours the mesh's own are reduced to, 12 if left out, and 0 leaves them
out. `smooth` is how many times over the surface is smoothed before it
is fitted, 0 to 60, 0 if left out. The form's `radius` is half the length of the mesh's longest side
(24 if left out), its one point is its foot, and `fill` false leaves a
shell `thick` through. A mesh added with no `colour` comes in its own colours.

A call that cannot be built is refused whole, with the reason, and changes
nothing. Claude then sees why (for example "the form is too large to
build") and can correct the request.

### The camera and screenshots

`move_camera` takes a path of one or more legs. Each leg has a `position`,
a `look_at` point and, optionally, the `seconds` it takes. A leg with a
time is flown smoothly and one without is a jump, so a single leg places
the camera and several legs fly it round a build.

`take_screenshot` returns the window as you see it, or the 3D view alone
when asked for it without the panel. With `set_view` Claude can first hide
the rulers, rings, arrows and dots, for a picture of the bricks alone; the
pictures in this documentation were taken that way. A notice that Claude's
own call put up is never in the picture. A screenshot asked for
while the camera is flying is taken when the camera arrives. The picture is
at most 1280 pixels wide unless Claude asks for another width, because a
picture is costly for a model to read and a window's full width is seldom
needed.

`start_gif` and `stop_gif` record the window as an animated GIF, as the
**Record GIF** button does ([features.md](features.md#recording-a-gif)):
for a flight of the camera, or a form changing as Claude changes it.
`start_gif` takes the same `panel` choice as a screenshot, a `size`
(`full`, `half` or `third` of the window) and a `rate` (10, 20 or 25
pictures a second). The file goes to `Pictures/brickloft` under a name
with the date and time, and nowhere else: neither tool takes a path. The
recording is not sent to Claude. `stop_gif` returns where the file is, how
long it plays, how many pictures it holds, its size, and how long each
picture took the editor. A recording left running stops by itself at the panel's
**Longest recording** (1 minute unless changed) or 64 MB for each of its
minutes; `start_gif` says which. In an editor with a window the saved file
is also put on the clipboard as a file; a hidden editor leaves the
clipboard alone.

## Coordinates

All lengths are in microbricks, the smallest brick's width, which is a
fifth of a stud. A value may end in a half. The z axis points up.

`get_workspace` gives each form's position three ways:

- **`place`** is where the form stands within its grid.
- **`box_in_grid`** is the box its bricks fill within that grid: low
  corner, high corner and size. Two forms on the same grid can be set an
  exact distance apart from these.
- **`box_in_world`** is the same box's extent and centre in the world. It
  differs from `box_in_grid` when the grid has been turned or moved, and it
  is what the camera's coordinates are measured in.

`measure_between` gives the relative position of two forms directly: the
vector and distance between their centres in the world, and the gap between
their boxes along each axis, where a negative gap is an overlap.

## Security and privacy

The connection is built on the rule that nothing arriving over it is
trusted.

**It is off by default.** The editor listens only while the box is ticked
(or after `--claude` or `--hidden`), and the setting is not remembered between runs.

**It listens on this computer only.** The listener is bound to
`127.0.0.1`, the address that means "this computer", so no other machine on
your network or the internet can connect to it.

**It refuses web pages.** A web page open in your browser could otherwise
try to send requests to a local port. Every request must be addressed to
this computer by name, and a request that a browser sent from a page
elsewhere is refused. This is the protection the MCP specification requires
of local servers against DNS rebinding.

**It has no password.** Any program already running on your computer under
your account can connect while the box is ticked. Such a program could
already read your files, so the connection gives it nothing beyond what the
tools below allow.

**The tools are narrow.** They read and change the forms in the workspace,
move the camera, and take a picture of the editor's own window. No tool
runs a command, reaches the network, or starts the game. Two write a
file, each in one folder only: `start_gif` a recording in the pictures
folder, and `save_world` a world in the game's worlds folder. A world's
name is cleaned of anything but a file name (no slash, no `..`, no drive
letter), and a world already there is replaced only when `replace` is
true. Saved forms, reports and the clipboard are out of reach.

**One folder of files can be read, and only by name.** `list_meshes`
gives the names and sizes of the mesh files in the editor's imports
folder, and an `imported` form is built from one of them. Those are
files you opened in the editor yourself. A name must be sixteen
hexadecimal digits and one of three endings, so it has no slash, no
`..` and no drive letter in it, and a name of any other shape is refused
by the parser before any file is looked for. No tool takes a path, and
no tool returns a file's contents: what comes back from a mesh is its
bricks.

**Every value is checked.** Settings are read by the same parser that reads
a saved form and built under the same limits as any form. A request's size,
the number of forms, points and colours, the camera's range and a flight's
length are all capped.

**What leaves your computer.** The editor itself sends nothing anywhere.
What Claude reads through the tools, which is the forms' settings and any
screenshots it takes, goes to Claude as part of your conversation, under
the terms of the client you use. A screenshot shows the editor's window
only, including the panel, and never the rest of your screen.

## How it works

The editor speaks MCP's Streamable HTTP transport. The client sends each
message as an HTTP POST to `/mcp`, and the editor answers with one JSON
message. The other MCP transport has the client start the server as a
hidden child program, which suits a tool with no window. The editor is a
window you already have open and want to watch, so the client has to reach
a program that is already running, and a local address does that.

A tool call arrives on a listener thread and is handed to the editor's
frame loop, which carries it out between drawing two frames and hands the
answer back. The workspace is therefore only ever changed from one place,
and a change made by Claude is fitted and drawn in the same frame as one
made by hand. `get_jobs` is the one exception: it changes nothing, and
the listener thread answers it from a list of the work under way that the
frame loop keeps current, so that it is answered while the frame loop is
busy with another call (see [Long work](#long-work)).

The code is in [editor/src/mcp.rs](../editor/src/mcp.rs), and the tools'
names, descriptions and schemas are in
[editor/src/mcp_tools.json](../editor/src/mcp_tools.json). The HTTP is
written on the standard library's sockets with no web server dependency,
since one request is one small message. The code is the same on Windows,
macOS and Linux and holds no file paths.

## Limits

- The connection is part of the desktop program only. A browser page
  cannot listen for connections, so the optional browser build has no such
  box.
- One port is used, 7878 unless `--port` gives another. If another
  program has it, the box unticks itself and the panel says why. A hidden
  editor that cannot have its port stops, saying why on its standard
  error.
- Claude can read **Most cells in one form** (`get_workspace`) but not
  set it: it is a setting of the player's computer, as **Tooltips** is,
  and no tool changes those.
- Claude cannot yet read a point cloud or copy the workspace to the
  clipboard. Both are planned (see [future-work.md](future-work.md)).
- The live tests so far were made with a script acting as the client. The
  tools were called against a running editor on Windows; macOS
  and Linux run the same code and have not been tried.
