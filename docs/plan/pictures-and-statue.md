# Blueprint: paintings, cartoon portraits and the statue

This blueprint covers three pieces of new procedural content. Paintings
get seventeen subjects built from one scene machinery, sizes up to a mural,
and are drawn with triangles as the user's example pictures are: every
sloped edge between two colours is a box split along its diagonal,
stretched where the edge is shallow or steep. Portraits become original
cartoon characters drawn the same way, with a composition that varies by
seed. The statue is a new form: a
subject and a pose, each chosen on a slider, built as a distance function
from a skeleton and fitted cell by cell.

All lengths are in cells (microbricks). A figure in the game stands about
30 cells tall (the comment on `Furniture::usual_size` in
[furniture.rs](../../core/src/furniture.rs)).

| Part | What it adds | Main recommendation |
|---|---|---|
| [1. Paintings](#part-1-paintings) | `Subject`, `Hour`, `Season`, `Brushwork`, `Finish` in the furniture `Look`; a scene module; `lattice.rs` | Seventeen subjects as recipes over one library of layers and objects. Objects are outlines on the lattice whose sloped sides take slopes a box of up to 4 by 4 draws; a laying pass covers each sloped side with boxes split into two colours, and the inside of each region with rectangles, as the examples are laid. Facets of a few tones by default, strokes along a flow field as a choice, and Glow as a finish. Five detail tiers from the canvas's shorter side. |
| [2. Portraits](#part-2-portraits-original-cartoon-characters) | `Character`, `Expression` in the furniture `Look`; a `Composition` drawn from the seed | Thirteen characters (twelve new and today's sitter), flat in the picture plane, laid as paintings are. The head stands at a third, a half or two thirds of the width, turned or head on, close up, head and shoulders or half length, before a scene of its own. Eyes, brows, hair and brims are split boxes, as in the example portraits. |
| [3. Statue](#part-3-statue) | `Form::Statue`, `Spec::statue` | Five subjects (Bust, Figure, Angel, Rider, Lion) with 2 to 5 poses each, every pair of poses of a subject at least 15% apart in outline. A skeleton of round cones and ellipsoids joined by the smooth minimum, fitted by `fit_volume`, on a block, a pedestal from the pillar code, or nothing. Bronze and gilt written as the game's metal. |

Work this depends on: [furniture.md](furniture.md) replaces furniture
styles with per-kind settings in a struct `Look`, fixes the picture frame's
width by size (`share(least, 0.08, 1, 4)`, with the moulded liner from 40
cells across) and leaves the picture's own settings to this blueprint.
[architecture.md](architecture.md) adds `core/src/pillar.rs`, whose
pedestal the statue can stand on.

Python sketches of the methods below were written outside the repo to
judge the look and count bricks before any Rust is written. Their numbers
are quoted where they decide something; they are measurements of a sketch,
and the Rust tests in each part are what will hold the real code to them.
Parts 1 and 2 were sketched a second time after the user's example
pictures, and quote both rounds.

---

## Part 1. Paintings

> **Changed on 2026-11-18 by the user.** The picture now comes from a
> prompt, through the local picture model of trellis.md, or from a
> picture file. The drawn subjects below are dropped. What stays is how a
> picture is laid in bricks: the split cells, the stretched wedges and the
> tests of the share of triangles. The input becomes a picture cut to the
> cells and colours instead of drawn outlines. See the README, "Paintings
> and statues from prompts".

> **Changed on 2026-11-17, after the user saw the sketches.** The first
> sketches were drawn almost entirely in square cells, and the user judged
> them dull. The user's own example pictures (1.1) are drawn with
> triangles: every edge between two colours that is not level or upright
> is the diagonal of a box split into two colours, and many of those boxes
> are stretched to 2, 3 or 4 to 1. This part now draws a painting the same
> way. Each object is a set of outlines on the lattice, and a laying pass
> covers every sloped side with split boxes, square cells being kept for
> the inside of a region and for edges that are level or upright.
>
> Further requirements:
> - The editor today offers three subjects, and the user saw only two
>   that differ. The many subjects of 1.1 stand.
> - A **Glow** choice lights the whole picture, as one example is lit.
> - Tests measure the share of triangles among the bricks on colour edges
>   and forbid staircases (1.6).

### 1.1 Research summary

#### What the user's example pictures do

The four pictures in `Brickadia/Examples/` (outside the repo) were read
brick by brick with a dump tool, and each brick's asset, size, direction
and rotation was turned into its shape seen face on, with the tables
`orient::Solver` uses. Every wedge in them has its triangle in the picture
plane; none slopes in depth. Two of them use the game's
`PB_DefaultMicroRamp` as well as `PB_DefaultMicroWedge`. The ramp is the
same shape as the wedge in another pose: laid as the shape that leaves no
two bricks overlapping, it is the wedge's canonical shape with its axes
turned, so Brickloft can draw every such brick with the wedge it writes
already. Counts include the frame's bricks.

| Example | Subject | Cells | Bricks | Colours | Triangles | 1:1, 2:1, 3:1 and over | Sloped share of colour-edge length | Cells split in two colours | Triangles among bricks on a colour edge | Area in squares |
|---|---|---|---|---|---|---|---|---|---|---|
| 22-36-14 | mountains over a lake, with reflections | 27 × 15 | 202 | 12 | 78% | 83, 56, 18 | 46% | 30% | 73% | 68% |
| 22-36-50 | a city at dusk, all Glow | 30 × 17 | 96 | 24 | 65% | 30, 4, 28 | 27% | 16% | 63% | 84% |
| 22-37-12 | a girl, head turned, hand at her chin | 13 × 24 | 256 | 12 | 84% | 127, 68, 20 | 69% | 55% | 81% | 37% |
| 22-37-39 | a girl with green hair, arm raised, a star | 16 × 24 | 268 | 11 | 74% | 94, 91, 12 | 63% | 42% | 68% | 55% |

What the table and the reconstructed images show:

- **Every non-level edge is a diagonal, and none is a staircase.** No
  example has two square corners one cell apart on a diagonal between the
  same two colours. Edges that are level or upright in the subject (the
  horizon, the frame, a tower's side) stay as square brick sides, which
  is why 31% to 73% of the colour-edge length is still level or upright.
- **Two colours share a cell by splitting it.** 90% to 100% of the
  triangles share their box with a second triangle of the other colour,
  and 88% to 100% of those pairs are two colours. No brick lies behind
  another. The game therefore accepts two wedges in one box when their
  halves are complementary, as the lathe fitter already lays them at a
  crease (`fit_lathe`).
- **Which edges are 45° and which stretched follows the subject.** In the
  landscape and the city most stretched wedges lie flat (58 flat against
  16 steep, and 28 against 4): ridges, roofs, perspective lines of floors
  and reflections. The city's floor lines run to 7:1. In the portraits
  most stretched wedges stand steep (54 against 34, and 71 against 32):
  locks of hair, an arm, the line of a cheek. Small features are 45°:
  snow caps, stars, eyes and the corners of a rounded shape.
- **Curves are polygons of 1:1 and 2:1 sides.** An eye is two or three
  cells of 45° halves: a white triangle, an iris triangle beside it and a
  dark lash above. A mouth is one split box. A hood's round edge is a
  rectangle with its corners cut at 45°. A five-pointed star is points of
  1:2 and 1:3 triangles round a square middle.
- **Plain fill is the inside of a region.** 37% to 84% of the area is in
  rectangles, most in the sky, the water and large garments. At 0.19 to
  0.82 bricks per cell, a picture costs about what its outlines cost.
- **Composition is varied.** The city puts its tallest tower in the left
  third and lights the right. The landscape faceted its green hills into
  four tones. Neither portrait is centred and face on: one has the head
  in the left part of the picture (its face's middle at 0.35 of the
  width), turned three-quarters, cropped at the waist, a hand at the chin
  and light falling in diagonal streaks behind; the other shows the
  figure from the waist with an arm raised across, the head turned, and
  a star in the lower corner before a panelled wall.

#### What Van Gogh's brushwork is, and what survives in bricks

Four traits of Van Gogh's late paintings carry over to a picture made of
microbricks, because each is a property of colour areas and their edges
and not of paint texture.

1. **Strokes follow the form.** In the Saint-Rémy paintings everything is
   "depicted with powerful rhythmic lines and swirling brushstrokes"
   (National Gallery, London, on *A Wheatfield, with Cypresses*,
   [Smartify](https://smartify.org/artworks/vincent-van-gogh-a-wheatfield-with-cypresses)).
   The strokes run along the slope of a hill, round a star, up a cypress.
   In bricks a stroke is a thin band of one tone a few cells long, so its
   direction is visible as long as neighbouring bands differ in tone.
2. **The sky of *The Starry Night* is eddies of many sizes.** Ma et al.
   measured the brushstrokes of its 14 eddies and found that their sizes,
   spacing and luminance follow Kolmogorov's scaling of real turbulence
   ("Hidden turbulence in van Gogh's *The Starry Night*", *Physics of
   Fluids* 36, 095140, 2024, [doi:10.1063/5.0213627](https://doi.org/10.1063/5.0213627)).
   For a design this means a few large vortices and more small ones, not
   one swirl and not a uniform noise.
3. **Complementary colour.** In April 1885 Van Gogh copied out for Theo
   Charles Blanc's account of complementary pairs and of "the law of
   simultaneous contrast", by which each colour of a pair intensifies the
   other (letter to Theo, about 13 to 17 April 1885,
   [webexhibits transcription](https://webexhibits.org/vangogh/letter/15/401.htm)).
   His night pictures set yellow lights against blue; his fields set red
   poppies against green. In a palette of 32 colour numbers this becomes a
   rule per subject: one accent from the complement of the dominant hue.
4. **Outlines and flat areas.** Van Gogh took "strong outlines, bold
   colors and the absence of shadows" from the Japanese prints he
   collected (CNN on the Van Gogh Museum's 2018 exhibition *Van Gogh &
   Japan*, [cnn.com](https://amp.cnn.com/cnn/style/article/japan-van-gogh-art)).
   The user's examples have flat areas but no dark outlines: they part
   regions by tone alone. Outlines are therefore left out (open
   question 5).

The cypress is his recurring vertical: in June 1889 he wrote that the
cypresses kept occupying his thoughts and compared their line and
proportion to an Egyptian obelisk (letter to Theo, 25 June 1889,
[webexhibits](https://www.webexhibits.org/vangogh/letter/20/596.htm); on the
series, [the Met](https://www.metmuseum.org/art/collection/search/436535)).
Several subjects below use it as the near object that frames a picture.

Impasto, the thickness of the paint, is the one trait that is a matter of
depth. Section 1.3, step 9, weighs it.

#### Strokes along a field, as painterly rendering does it

Hertzmann's painterly renderer places curved strokes that follow the
direction normal to the image gradient, which is along the edges and
contours of a picture, and paints coarse strokes first and fine ones over
them ("Painterly rendering with curved brush strokes of multiple sizes",
SIGGRAPH 1998, [doi:10.1145/280814.280951](https://doi.org/10.1145/280814.280951)).
Brickloft has no source image, but each object of a scene knows its own
contour, so it can give the stroke direction directly: along a ridge,
round a disc, up a trunk. That is the flow field of step 5.

Curl noise gives a divergence-free field from the curl of a noise
potential (Bridson, Hourihan and Nordenstam, "Curl-noise for procedural
fluid flow", 2007, [doi:10.1145/1239451.1239497](https://doi.org/10.1145/1239451.1239497)).
It needs a smooth noise and its derivatives, and it puts eddies where the
noise has them. A sum of hand-placed vortices puts them where the
composition wants (beside the moon, between two stars), costs a few
divisions per vortex, and needs no sine. The first sketch used vortices of
the form in step 5, and the sky read as swirls from a canvas 48 cells
across.

#### What the first sketch got wrong

The first sketch drew each cell as one colour, and cut a cell into two
45° triangles only where a region was declared sloped. Three faults
followed from that. Edges that were not declared sloped became staircases,
which is what the user saw. A shallow edge such as a ridge or a roof in
perspective could only be a staircase or a run of 45° cuts, since a cell
on its own cannot be a stretched triangle. And strokes one cell wide with
cut ends read as speckle. Drawing objects as outlines on the lattice
(1.3, step 3) removes the first two faults: a side of slope 1:3 is three
cells of one stretched wedge, and no cell has to guess which way an edge
runs. Strokes become thin bands with sloped sides (step 5).

#### What the second sketch measured

A second sketch, outside the repo, draws the method of 1.3 in Python for
four subjects at the usual inside of 48 by 36 cells (two seeds each) and
for the portraits of Part 2:

| Sketch | Bricks | Bricks per cell | Triangles among bricks on a colour edge | Staircases |
|---|---|---|---|---|
| City at dusk | 189, 224 | 0.11, 0.13 | 50%, 51% | 0, 0 |
| Christmas at night | 336, 339 | 0.19, 0.20 | 69%, 69% | 2, 2 |
| Windmill at sunset | 216, 437 | 0.13, 0.25 | 57%, 67% | 0, 2 |
| Mountain lake | 268, 268 | 0.16, 0.16 | 63%, 60% | 2, 3 |
| Four portraits, 34 by 44 | 239 to 344 | 0.16 to 0.23 | 51% to 66% | 0 to 2 |

The Christmas pictures and one of the lakes reach the examples' range
of 63% to 81%; the city and the close-up portrait fall short. Their losses are
cells where three colours meet or a front object cuts a back object's
sloped side off the lattice. The sketch leaves 14 to 69 such cells whole,
and they make the few staircases left. The Rust laying pass has to do
better at those cells (1.3, step 6, part c) for the tests of 1.6 to pass.
Today's flat sunset of 46 by 34 is about 150 bricks (docs/algorithm.md,
"Pictures"); the sketches cost from a little more than that to three
times as much.

#### Which subjects are distinct as pictures

A subject is kept when its composition (what lies in which layer, and the
shape of its dominant objects) differs from every other at 48 by 36. Time
of day and season change the sky, the lights and the snow, but not the
composition, so they are settings and not subjects.

| Subject | What it is at brick scale | Kept or dropped |
|---|---|---|
| Village | a row of houses and a spire along a low horizon, a field before it, a cypress at one side; at night the swirling sky of stars | kept; *The Starry Night* is this at night |
| Christmas | one cottage with a snowy roof and lit windows, a fir hung with lights and a star, falling snow | kept (asked for); its fir and snow make it distinct from a village in winter |
| City skyline | two rows of towers in perspective, their floors lit, over a river with their reflections | kept (asked for) |
| Café street | a street in one-point perspective, a lit awning, tables, starry sky in a strip between the houses | kept from 28 cells; below that the perspective is a smear |
| Cottage garden | one cottage close up, flower beds of coloured dots, a fence, a path | kept; one large house is a different picture from many small ones |
| Harbour | a quay with houses, moored boats with masts, water with broken reflections | kept |
| Seascape | open sea with waves, a ship, by seed a lighthouse on a cliff; calm or storm by seed; at dusk the sun on the water | kept; takes over today's sunset |
| Mountain lake | snow peaks, wooded slopes in facets, a lake that mirrors them | kept; takes over today's landscape, and is the first example's subject |
| Wheatfield | gold field with strokes along its rows, a cypress, olive trees, swirling clouds, poppies | kept |
| Windmill | a low horizon, a windmill whose sails are a cross, a canal running back | kept |
| Forest path | trunks as verticals, a canopy band, a path narrowing into the distance, patches of light | kept; the one subject with no horizon line |
| Desert | dunes with a lit and a shaded side split at the crest, a low sun, an oasis | kept |
| Almond blossom | branches across a turquoise sky, white and pink flowers, no horizon | kept |
| Sunflowers | a vase on a table edge, sunflower heads, yellow on yellow with a blue line | kept |
| Fruit and jug | a bowl of round fruit, a jug, a cloth with folds | kept |
| Skaters | a frozen pond with many small figures, bare trees, a village far off | kept as the genre scene |
| Abstract | rectangles, bands, arcs, or swirls of strokes alone | kept, with today's three and one new |
| Winter village | a village with snow | dropped: the Village in the Winter season |
| *The Starry Night* as its own subject | | dropped: the Village at Night |
| Sunset over water | | dropped: the Seascape at Dusk, calm |
| Drawbridge over a canal | | dropped: the same canal and flat land as the Windmill, with a structure no more distinct than its sails |
| Bedroom interior | | dropped: furniture in perspective does not read below about 128 cells, and the Furniture form already builds rooms |
| Irises in a vase | | dropped: differs from Sunflowers only by petal shape, which is three cells at 48 by 36 |
| Blossoming orchard | | dropped: at 48 cells a tree in blossom is a pink ball like any tree; Almond blossom keeps the subject close up |
| The sower, the harvest | | dropped as subjects: a figure in the Wheatfield at the largest tier |
| Night café interior | | dropped: an interior in perspective; the Café street keeps the lamp-lit night |

### 1.2 Data model

The picture's settings join the per-kind `Look` of
[furniture.md §2.2](furniture.md#22-data-model), as further optional
fields, each `None` for Random:

```rust
// proposed: added to furniture::settings::Look (furniture.md §2.2)
pub subject: Option<Subject>,
pub hour: Option<Hour>,
pub season: Option<Season>,
pub brushwork: Option<Brushwork>,
pub finish: Option<Finish>,

// proposed: core/src/furniture/painting.rs
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Subject { Abstract, AlmondBlossom, Cafe, Christmas, City, Cottage, Desert, ForestPath, FruitAndJug, Harbour, MountainLake, Seascape, Skaters, Sunflowers, Village, Wheatfield, Windmill }
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Hour { Day, Dusk, Night }
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Season { Summer, Autumn, Winter }
/// Regions in facets of a few tones, as the examples are; or strokes along the flow over them
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Brushwork { Facets, Strokes }
/// Written as plastic, or every brick inside the frame as the game's glowing material
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Finish { Paint, Glow }
```

Each enum has a `WORDS` table as furniture.md's enums do, so the save line
reads `look = subject:harbour,hour:night,brushwork:facets,finish:glow`.
The tick `extra` stays as the mount.

A subject is a recipe, which is data:

```rust
// proposed
struct Recipe {
    /// the sky, or none (Forest path, Almond blossom, the still lifes, Abstract)
    sky: Option<Sky>,
    /// layers from the back: Far, Middle, Near, Front
    layers: &'static [Layer],
    /// which hours and seasons the subject offers; the panel shows a drop-down only where there is a choice
    hours: &'static [Hour],
    seasons: &'static [Season],
    /// the shorter side under which the panel notes that the subject is too small to show itself
    least: i32,
}
struct Layer { depth: Depth, ground: Ground, things: &'static [Place] }
enum Depth { Sky, Far, Middle, Near, Front }
/// a ridge (hills, dunes, a skyline's base), a flat band (water, a field, a table), a mirror of the layers above (a lake), or none
enum Ground { Ridge { height: (f64, f64), waves: (f64, f64) }, Band { top: (f64, f64) }, Mirror, None }
/// how many of a thing a layer holds, as a range per 100 cells of width, its size as a share of the canvas's height, and the tier it appears from
struct Place { thing: Thing, count: (f64, f64), size: (f64, f64), from: u8 }
enum Thing { House, Church, Tower, Cottage, Windmill, Boat, Ship, Lighthouse, Cypress, Fir, Broadleaf, Olive, Palm, Bush, Fence, Figure, Skater, Snowman, Awning, Lamp, Table, Vase, Bloom, Fruit, Jug, Cloth, Branch, Peak, Dune, Wave, Moon, Sun, Star, Cloud }
```

The scene a recipe makes is a list of placed objects, and each object
draws itself as patches: outlines on the lattice, each with a colour role.
An outline is a polygon and not a rule asked cell by cell, because a cell
on its own cannot say where a sloped side runs between lattice points, and
a stretched wedge needs to know exactly that.

```rust
// proposed
struct Object {
    thing: Thing,
    depth: Depth,
    /// where its foot is and how large it is, in cells of the canvas
    at: DVec2,
    size: DVec2,
    /// numbers of its own for its details, so that adding detail at a larger size moves nothing else
    numbers: u64,
}
/// A polygon whose corners are lattice points and whose sides are each
/// level, upright, or a slope that one box of at most `leg` by `leg` cells
/// can draw (see `lattice::snap`).
struct Outline { corners: Vec<[i32; 2]> }
/// One region of an object as drawn: its outline and its colour role
struct Patch { outline: Outline, role: u8 }
/// A part's tones: 2 to 4 colour numbers next to each other in value, and an optional accent
struct Tones { ramp: [u8; 4], len: u8, accent: Option<u8> }
```

The bricks of the inside are of two kinds before they become `CellBrick`s:

```rust
// proposed: core/src/lattice.rs (new: the laying pass, shared with portraits)
/// A box split along one diagonal into two colours: two wedges in one box.
struct Split { min: [i32; 2], ext: [i32; 2], rising: bool, below: u8, above: u8 }
/// A rectangle of one colour.
struct Fill { min: [i32; 2], ext: [i32; 2], colour: u8 }
```

#### How the colours are numbered

Colour numbers 0 to 2 stay the frame, liner and mount (`FRAME`, `LINER`,
`MOUNT` in [pictures.rs](../../core/src/furniture/pictures.rs)). From
`FIRST` (3) each subject numbers its tones by role in a table, at most 29
of them, inside `MOST_COLOURS` (32) of
[paint.rs](../../editor/src/paint.rs). The examples use 11 to 24 colours;
the first sketch's village used 21.

[paint.rs](../../editor/src/paint.rs) gains one hand-made Day set per
subject, named as today (`"harbour painting"`), and two sets derived from
it for Dusk and Night by a fixed tint: every colour is mixed towards a
deep blue (Night) or a warm violet (Dusk), except the roles marked as
light (windows, lamps, stars, moon, sun), which keep their colour. That
puts yellow lights on blue at night, the complementary pair of 1.1, in
every subject at once. A derived set that reads badly gets a hand-made
override. Autumn and Winter are further sets for the subjects with
seasons. `Furniture::colours()` returns the subject's name, and the
**Colours** drop-down lists its sets as today.

#### The panel

For a painting the furniture panel shows, in this order: **Subject**
(Random first, then alphabetical), **Time of day** and **Season** where the
subject offers more than one, **Brushwork** (Facets, Strokes), **Finish**
(Paint, Glow), **Colours**, the existing **Width**, **Depth** and
**Height** sliders, and the mount tick. A **Canvas** drop-down beside the
sizes sets width and height to a preset and is not saved:

| Canvas | Outside the frame (landscape) | Inner short side, frame and no mount | Tier |
|---|---|---|---|
| Miniature | 16 by 12 | 10 | 1 |
| Small | 32 by 24 | 22 | 2 |
| Usual | 48 by 36 | 32 | 3 |
| Large | 96 by 72 | 66 | 4 |
| Grand | 160 by 120 | 112 | 5 |
| Mural | 256 by 192 | 184 | 5 |

A second drop-down, **Shape**, picks Landscape (4:3), Portrait (3:4),
Square, or Panorama (2:1); the presets follow it. The sliders still take
any size up to `2 * MAX_SPAN`. A painting whose inner short side is under
the subject's `least` shows one line in the panel: "Too small to show a
café street: shown simplified".

#### How it is saved, and old saves

The `look` line of furniture.md carries the five fields. A save from
before has the furniture `choice` field: 1 sunset, 2 landscape, 3 abstract
(`SUBJECTS` in pictures.rs). They map to Seascape with Hour Dusk and a
calm sea, Mountain lake, and Abstract. The picture is drawn by the new
code, so an old painting opens as a new painting of the same subject and
not pixel for pixel as it was (open question 1).

### 1.3 Generation algorithm

The frame, liner and mount are laid as today by `picture()` in
[pictures.rs](../../core/src/furniture/pictures.rs). What changes is how
the inside is drawn and laid.

1. **The canvas.** `w` by `h` cells inside the frame and mount. The tier
   comes from the shorter side $`s = \min(w, h)`$:

   | Tier | $`s`$ | Longest leg of a sloped side's box, `leg` |
   |---|---|---|
   | 0 | under 8 | 1 |
   | 1 | 8 to 13 | 2 |
   | 2 | 14 to 27 | 3 |
   | 3 | 28 to 55 | 4 |
   | 4 | 56 to 111 | 4 |
   | 5 | 112 and over | 4 |

   The thresholds are set so that the usual painting (48 by 36 outside,
   about 32 inside) is tier 3, which has windows, faceted hills and
   vortices. `leg` limits the slopes, not the bricks: a side of slope 1:4
   that runs 8 cells across is one wedge of 8 by 2. The examples' slopes
   are all within 4 except the city's floor lines (5:1 and 7:1), which
   tier 3 draws as runs of 4:1 and 1:0.

2. **The composition.** The recipe's layers are walked from the back. For
   each, the ground is drawn from the seed (ridge heights and the
   frequency and phase of its triangle waves, as `landscape()` does
   today), then each `Place` draws its count and, for each object, a
   position and size. Positions are spread along the layer by a
   jittered spacing (an object's slot is $`[x_k, x_{k+1})`$ with a random
   share of the slot), so no two objects of one layer overlap more than
   the recipe allows. Every number is drawn in the same order whatever
   the tier: an object that appears only from tier 4 still draws its
   numbers at tier 1 and is then not placed. A painting made larger
   therefore keeps its composition and gains detail, which is the rug's
   rule (docs/algorithm.md, "A small rug": "the numbers drawn from the
   seed are drawn in the same order"). Each object's own details draw from
   `numbers`, a stream of its own. A vanishing point and a light
   direction are drawn once per painting, so that every tower's side face
   and every facet's lit side agree.

3. **Outlines.** Each object draws itself as patches (1.2). Straight sides
   come from the object's own geometry, with corners rounded to lattice
   points. A side whose step $`(\Delta x, \Delta y)`$ has a slope no box
   within `leg` can draw is replaced by two runs whose slopes are the two
   neighbours of its own in the Farey sequence of order `leg`. Two such
   neighbours $`a`$ and $`b`$ have $`a_x b_y - a_y b_x = 1`$, so

   ```math
   (\Delta x, \Delta y) = k_1\,a + k_2\,b, \qquad k_1 = \Delta x\, b_y - \Delta y\, b_x, \quad k_2 = a_x\, \Delta y - a_y\, \Delta x
   ```

   has whole $`k_1, k_2 \ge 0`$, and the side becomes $`k_1`$ boxes of the
   one slope and $`k_2`$ of the other, the longer run first. Curved
   outlines (the sun, the moon, a ridge from its triangle waves, a cloud,
   a bush, a fruit) come from the planar fitter's outline search (see
   "How this reuses `fit_planar`" below), given the object's distance
   function in its own box. The tier also decides what each object draws:
   the recipe table below.

4. **The label map.** The patches are painted back to front, by layer
   depth and then by order of placing, into a map of 12 by 12 samples a
   cell. Twelve is divisible by every leg up to 4 and by 6, so a stretched
   side falls between samples. Every sample is moved off the cell's
   middle by a fixed $`(0.13, 0.29)`$ of a sample, so that none lies
   exactly on a 45° diagonal; without that, 12 samples of every 45° cell
   went to one side or the other by the direction the polygon was drawn
   in, and every 45° box failed its fit in the sketch.

5. **Tones: facets and strokes.** Each patch takes its tone from its
   part's ramp. With **Facets** a large region (a hill, a roof, a sea, a
   garment) is split into two to four facets by lines from its own corners,
   and each facet takes the ramp's tone for how far it faces the light
   direction of step 2, as the example's hills are four greens. With
   **Strokes** the sky and other parts that take strokes are covered with
   bands along a flow field. The sky's field is a drift along a slow
   triangle wave plus a sum of vortices. A vortex at $`c`$ of size $`R`$
   and turn $`\sigma = \pm 1`$ adds, at a place $`p`$ with $`d = p - c`$
   and $`r = \lvert d \rvert`$,

   ```math
   v(p) = \sigma \, \frac{2.2\,R^2}{r^2 + R^2} \left( \frac{t}{r} - 0.25\,\frac{d}{r} \right), \qquad t = (-d_z,\ d_x)
   ```

   The first term turns round the centre and the second pulls in a little,
   so strokes spiral as in *The Starry Night* rather than make rings. The
   strength falls off as $`R^2 / (r^2 + R^2)`$, so a vortex rules near its
   centre and fades into the drift. The sum is normalised. The vortices
   are one large pair of opposite turn (an S, from tier 3), a halo vortex
   on every star and on the moon, and from tier 4 small eddies, one per
   3,000 cells of sky, each a third the size of the large pair. That gives
   few large and more small eddies, after Ma et al. Only additions,
   multiplications, divisions and a square root are used, so the field is
   the same to the last bit on any machine, which is the rule pictures.rs
   states for every shape in a picture. Other parts give their own
   direction: along a ridge's slope, round the middle of a bush, up a
   cypress, level for water. A stroke is a band one cell wide and 3 to 6
   long whose long sides take the allowed slope nearest the flow at its
   start, so it is two or three split boxes and not a row of cells. Its
   tone is the base tone moved one step along the ramp, up or down, or
   kept, at about 40%, 40% and 20%. A ramp holds tones close in value: in
   the first sketch a wall with a pale ochre among its tones read as lit
   patches and hid its windows.

6. **Laying.** The label map becomes bricks in four passes.
   - (a) Each sloped side of a patch that is still wholly visible after
     painting gives its boxes directly: a side of slope 1:3 from
     $`(0, 0)`$ to $`(6, 2)`$ is the boxes $`[0, 3) \times [0, 1)`$ and
     $`[3, 6) \times [1, 2)`$, each split along its diagonal, with the
     patch's colour on one side and what the map holds on the other.
   - (b) The cells where two colours still meet are covered by a search:
     every box up to `leg` by `leg` that holds such a cell is split along
     each diagonal, given the commonest label of each half, and kept as a
     candidate if under 3% of its samples disagree. Candidates are taken
     closest first and then largest first, and one is laid only where no
     earlier box lies.
   - (c) A cell no box fits (three colours meet in it, or a front object
     cuts a back object's sloped side off the lattice) is split along the
     diagonal that disagrees least, if under a quarter of it disagrees;
     only then is it left a whole cell of its commonest colour. A whole
     cell there is a step, so the sketch's remaining staircases came from
     this pass, and the Rust may try both diagonals of a 2 by 1 box here
     as well before giving up.
   - (d) Every other cell is one colour, and the cells are joined into
     rectangles by `pattern::joined`, as today.

7. **Bricks.** A `Split` is two wedge bricks in one box, their triangles in
   the picture plane and complementary, with the masks `lay_tiles` uses for
   a cut tile ($`0b0111`$ with $`0b1110`$, and $`0b1101`$ with $`0b1011`$),
   turned to the picture's plane and stretched to the box. A `Fill` is one
   brick, cut at the longest brick allowed.

8. **Glow.** With Finish Glow every brick inside the frame is written with
   the game's glowing material, through the `Stuff::Glow` path that a
   dressed pine's lights use in [brz.rs](../../editor/src/brz.rs); the
   frame stays as it is. The example city is lit this way, with a metal
   frame.

9. **Relief: weighed and not recommended.** A painting's impasto at true
   scale is a few millimetres on a canvas a metre wide, under a tenth of a
   cell at furniture scale. Raised by a whole cell, a stroke stands out by
   a fiftieth of a 48-cell picture, which exaggerates it 20 times, and the
   box must be two cells deep behind the frame's face. A raised band can
   also not share a box with its neighbour on the flat, so every split box
   on its edge becomes two boxes. A **Raised strokes** tick from tier 4 is
   open question 2.

#### How this reuses `fit_planar`

The planar fitter ([fit_planar.rs](../../core/src/fit_planar.rs)) turns
one solid, given by its distance function, into rectangles and right
triangles whose outline is one lattice polygon: each sloped side is the
hypotenuse of exactly one triangle, stretched as far as the side runs,
and the corners are chosen by a shortest-path search along each stretch
of the outline that runs one way. That is the examples' way of drawing an
edge, and pictures use it for the part it does well: step 3 asks it for
the outline of each curved object, and takes the polygon its search
chooses. Today `fit_planar` returns pieces and keeps the polygon to
itself; it gains a function that returns the outline, `fit_outline`, which
is its steps 1 and 2 without the filling.

It cannot lay a picture as it is, for five reasons:

- **One solid against nothing.** A picture is a map of many colours. Two
  neighbouring regions fitted one at a time would each choose their own
  corners along the edge they share, which leaves slivers between them or
  pieces of both in one cell.
- **A box per piece.** Each of its pieces owns its box outright, so it
  cannot put two colours in one box; the examples put 90% to 100% of
  their triangles that way. (The lathe fitter does lay two pieces in one
  box, at a crease; `fit_planar` does not.)
- **No front and back.** An object half hidden behind another has a
  visible outline that is not the outline of any one solid.
- **Any slope.** Its sides take any slope up to `max_ext`, a 9:1 as well
  as a 2:1. Pictures want a short list of slopes (step 3), so that a
  shallow edge of one object and the next read as the same line.
- **Closest fit, not evenest facets.** Its cost is the area of
  disagreement plus a price per corner, which picks a 3:1 side and a long
  flat for a circle 9 cells across where the user drew 2:1, 1:1 and 1:2
  (furniture.md §8.1). The barrel's hoops showed the user's preference;
  a picture's sun and eyes are the same case. Small round outlines (under
  10 cells) are therefore taken from a table, as the barrel's are.

Thin features fail in it as well: a stroke or a lash one cell wide is
half full in every cell it crosses, and the fitter settles such cells by
their neighbours, which can leave it empty. Pictures draw those as
polygons directly. The laying pass of step 6 is new code, in a module of
its own (`lattice.rs`), shared with the portraits.

#### The recipes

What each subject places, and what each tier adds. Tier 0 is every
subject's ground and sky as flat bands with one dominant object as a blot.

| Subject | Layers and things | Tier 1 to 2 | Tier 3 | Tier 4 | Tier 5 |
|---|---|---|---|---|---|
| Village | sky; far hills; middle houses and a church; near field; front cypress | hills, a band of houses, gables and spire, cypress | lit windows (night) or shutters (day), vortices, hills in facets | a nearer row with doors and chimneys, bushes | roof-tile strokes, smoke curling along the flow, a walker on a path |
| Christmas | night or dusk sky; snow ground in facets; cottage; fir; falling snow | cottage and fir silhouettes, star | lit windows, door, chimney, the fir's tiers lit and shaded, baubles as lozenges, stars | snowman, fence with snow caps, falling flakes as lozenges | icicles as thin steep wedges, carollers |
| City skyline | sky in bands; far towers (paler); near towers in perspective; river | two rows of blocks, pointed tops | towers' side faces running to the vanishing point at 3:1 and 4:1, floors lit as bands that follow them, a low sun | a bridge over the river, reflections broken by level ripples | antenna lights, boats |
| Café street | sky strip; houses both sides; street; awning, tables, lamp | the street wedge and a yellow block | awning, lamp glow in rings, cobbles as `Masonry` cobbles | tables and chairs, doors | seated figures |
| Cottage garden | sky; cottage; flower beds; fence; path | cottage with a rounded thatch, path | flowers as lozenges, fence posts | hollyhocks as upright runs, window boxes | a cat on the path, bees as single lozenges |
| Harbour | sky; houses on the quay; quay wall; boats; water | quay, houses, hulls | masts and furled sails, reflections broken every other row (as today's sunset) | rigging lines at 45°, mooring posts | gulls as two thin wedges, figures on the quay |
| Seascape | sky; sea; ship; cliff with lighthouse by seed | horizon, a hull, sails as triangles | wave crests in facets, the sun and its reflection at dusk | spray, the lighthouse's beam as a wedge of pale tone | rigging, gulls |
| Mountain lake | sky; peaks with snow; wooded slopes; lake mirroring them | peaks and the lake | snow caps, the peaks' lit and shaded faces, slopes in facets, the mirror image darker and cut by level ripples | a boat, a cabin | smoke, a figure fishing |
| Wheatfield | sky with cloud swirls; far blue hills; olive trees; wheat; cypress | gold band, cypress | strokes along the field's rows, cloud vortices | poppies in red (the complement of the green), olive trees | a reaper |
| Windmill | big sky (70% of the height); flat land; windmill; canal | tower and sails as a cross | sails along a slope a box draws (level, 2:1, 1:1 or 1:2), fields converging on the vanishing point, the canal narrowing back | a boat, a fence | figures, birds |
| Forest path | canopy band; trunks; path; light patches | trunks as upright runs, the path wedge | bark in facets, dappled light | ferns, a second rank of trunks | a walker |
| Desert | sky; dunes; oasis | dune bands with lit and shaded sides | crests sloping 2:1 and 3:1, palms, a low sun | cacti, ripples on the dunes as strokes | a camel train as small figures |
| Almond blossom | sky only; branches | one branch | twigs and flowers as lozenges | five-petal flowers, buds | petals with hearts, as the rug's flowers |
| Sunflowers | wall; table; vase; heads; leaves | vase and a yellow blot | heads with dark hearts, the vase's blue line | petals as a rose curve, leaves | seeds in the hearts as rings, a signature line on the vase |
| Fruit and jug | wall; table and cloth; bowl; fruit; jug | bowl and jug silhouettes | round fruit in three colours, cloth folds | one pale facet of light on each fruit, a stripe on the cloth | the jug's handle and spout, leaves on the fruit |
| Skaters | winter sky; far village; bare trees; ice | ice and trees | skaters as 3-cell silhouettes | skaters 6 to 8 cells tall with scarves in the accent colours | skaters with arms and legs posed, a sledge |
| Abstract | one of four compositions by seed | as today | as today | as today, with facets over the fields | swirls: the sky's flow field over the whole canvas with no objects |

The sunflower head and the almond flower are the rug's `bloom` (a lozenge
under 2.5 cells, a lozenge and a square under 5, a rose curve above), moved
out of `rug_garden` so pictures can call it. Its rose curve uses `atan2`,
`cos` and `powf`, which the picture rule forbids. For pictures the same
outline is computed without them: $`\cos\theta`$ and $`\sin\theta`$ are
the place's offsets over its distance, $`\cos(n\theta/2)`$ follows from
them by the multiple-angle formulas, with the half-angle formula
$`\sqrt{(1 + \cos\theta)/2}`$ for an odd petal count, and the power 0.6 is
replaced by a square root. The square root changes the edge by at most
$`0.026R`$, under half a cell for a flower under 19 cells in reach, which
covers every flower a picture draws. The curve is then turned into an
outline by `fit_outline` (step 3).

### 1.4 Existing modules to reuse

| Module | What is reused |
|---|---|
| [furniture/pictures.rs](../../core/src/furniture/pictures.rs) | `picture` (frame, liner, mount), `wave`, `FRAME`/`LINER`/`MOUNT`/`FIRST`; `abstract_` becomes the Abstract subject's first three compositions; `landscape`'s ridges become the `Ridge` ground |
| [fit_planar.rs](../../core/src/fit_planar.rs) | its steps 1 and 2 as `fit_outline`, for curved outlines; `row_span`, the exact integer test of which samples a stretched triangle holds, for the laying pass's masks |
| [pattern.rs](../../core/src/pattern.rs) | the cut-tile masks of `lay_tiles` (moved into a function both can call), `joined`, `Numbers`, `bloom` (moved out of `rug_garden`), `Masonry` for the café's cobbles |
| [shapes.rs](../../core/src/shapes.rs) | `CellBrick`, `CUBE`, the ramp masks |
| [furniture/parts.rs](../../core/src/furniture/parts.rs) | `Room`, `share` |
| [editor/src/brz.rs](../../editor/src/brz.rs) | `Stuff::Glow` for Finish Glow |
| [editor/src/paint.rs](../../editor/src/paint.rs) | `palettes`, `furniture_palette_names`, `MOST_COLOURS` |
| [report.rs](../../core/src/report.rs) | `spec_text`, `parse_spec`: the `look` words |

New: `core/src/lattice.rs`, with `snap` (step 3), the label map (step 4)
and the laying pass (step 6), used by paintings and portraits.

### 1.5 How detail scales with size

The tier table of step 1 and the recipe table above give it. In short, by
the inner shorter side:

| Inner short side | What appears |
|---|---|
| under 8 | bands of sky and ground and one blot, in whole cells and 45° cuts: a picture as seen across a room |
| 8 to 13 | horizon, the dominant silhouettes, sun or moon; slopes of 1:1 and 2:1 |
| 14 to 27 | gables and spires, cypresses and firs, stars as lozenges; slopes to 3:1 |
| 28 to 55 | windows and floors, facets in two to four tones, the large vortex pair; slopes to 4:1 and 3:2 |
| 56 to 111 | a nearer row of buildings, chimneys, figures as silhouettes, flowers as lozenges, small eddies; the same slopes in boxes twice as long |
| 112 and over | figures with limbs, roof tiles and bark in facets, flowers as rose curves |

### 1.6 Test plan

1. **Every subject draws at every size.** For each subject, hour and
   season, canvases from 5 by 5 to 320 by 240 (the six presets and
   both shapes) draw without panicking, every cell's colour number is
   under `3 + roles` of its subject, and no brick lies outside the box.
2. **Same seed, same picture.** For three seeds per subject at 48 by 36,
   a hash of the brick list equals a pinned value. A pinned hash fails if
   a sine or power creeps in and gives a different last bit on another
   machine's library, so the hashes are checked on the two machines the
   project builds on.
3. **Composition is kept across sizes.** For each subject and seed, the
   list of objects placed at 48 by 36 and at 96 by 72, less those whose
   `from` tier is above 3, is the same list of things in the same order,
   and each object's position as a share of the canvas differs by under
   one cell of the smaller canvas.
4. **Subjects differ.** Each subject's map at 48 by 36, seed 1, reduced to
   its layer depth per cell and scaled to 12 by 9, differs from every
   other subject's in at least 30% of cells, or the two subjects' sets of
   things share under half their members.
5. **Detail grows with size.** The number of distinct patches is the same
   or more at each tier than at the one before, for every subject, and
   strictly more from tier 2 to tier 4.
6. **Triangles on colour edges.** At 48 by 36, for every subject and
   three seeds, at least 60% of the bricks with a colour edge on their
   outline are wedges. A brick has a colour edge if a side or its
   diagonal has another colour across it. The examples give 63% to 81%;
   the sketch gives 50% to 69%, so this test holds the Rust to the
   examples and not to the sketch.
7. **No staircases.** At 48 by 36 and 96 by 72, there are no two square
   corners one cell apart on a diagonal between the same two colours (two
   2 by 2 windows, each three cells of one colour and one of another,
   diagonal neighbours). The examples have none; the sketch has up to 3.
8. **Every split box is two colours.** No `Split` has the same colour on
   both sides, no two boxes overlap, and every cell of the canvas is in
   exactly one box or rectangle.
9. **Sides are allowed slopes.** Every `Outline` that `snap` returns has
   sides that are level, upright, or a slope with both legs at most `leg`
   once divided by their common factor.
10. **Brick counts.** At 48 by 36, Facets give under 0.35 bricks per cell
    (the sketch: 0.11 to 0.25) and a Mural of each subject is under 30,000
    bricks.
11. **Time.** A 256 by 192 painting builds in under 300 ms on one thread,
    and 48 by 36 in under 10 ms.
12. **Glow.** With Finish Glow every brick inside the frame is written
    with the glowing material and the frame's are not.
13. **Old saves.** A furniture line with `choice` 1, 2 and 3 for a painting
    reads as Seascape (Dusk, calm), Mountain lake and Abstract, and `look`
    round-trips through `spec_text` and `parse_spec`.

### 1.7 Open questions

1. Should old paintings keep today's three drawing functions so that they
   open exactly as they were, or open as the new subject of the same name?
2. Is a **Raised strokes** tick wanted, raising the lightest strokes a
   cell for a relief at tier 4 and up?
3. Are seventeen subjects the right list? Candidates left out: a volcano,
   an aurora over the mountain lake (a night sky variant), a lighthouse as
   a subject of its own (it is a seed choice in the Seascape).
4. Should the Night and Dusk sets be derived by a tint, with hand-made
   overrides where needed, or hand-made for every subject (about 50 sets)?
5. The examples part regions by tone alone. Should a dark outline round
   near objects (Van Gogh's, from the Japanese prints) be offered at all?
6. Should slopes steeper than 4:1, which the example city uses for its
   floor lines (5:1 and 7:1), be allowed from tier 4?

---

## Part 2. Portraits: original cartoon characters

> **Changed on 2026-11-18 by the user.** Portraits come from prompts too,
> with random presets, as paintings do (README, "Paintings and statues
> from prompts"). The drawn characters below are dropped; the notes on
> composition become the wording of the presets.

> **Changed on 2026-11-17, after the user saw the sketches.** The
> portraits are drawn with triangles as the paintings are (Part 1's
> note), and they must not all look alike. In the first sketches every
> character sat in the middle, head on, at the same scale, so only the
> headwear told them apart. The user's two example portraits (1.1) do
> neither: one has the head left of the middle and turned, the other the
> figure from the waist with an arm raised. Composition becomes four
> choices made by the seed:
> - where the head stands across the picture: a third from the left, the
>   middle, or a third from the right;
> - which way it turns: three-quarters left, head on, three-quarters
>   right;
> - the scale: a close-up cropped by the frame, a head and shoulders, or
>   half the body with arms and a prop;
> - a scene for the character behind it (a ship's deck, space, a tower
>   room, rooftops at night), not only a plain or patterned ground.
>
> Tests measure the spread over seeds (2.6).

### 2.1 Research summary

#### Shape language and proportion

Character designers read basic shapes as character: circles and ovals as
friendly and soft, squares as steady and strong, triangles as sharp,
energetic or threatening. The Walt Disney Family Museum's education
material describes shape language as using familiar shapes to communicate
meaning and personality without words
([waltdisney.org](https://www.waltdisney.org/education/education-resources));
the associations of each shape are set out in practitioners' guides such
as [Dream Farm Studios](https://dreamfarmstudios.com/blog/shape-language-in-character-design/),
which also tie a strong shape language to a readable silhouette. These are
studio conventions, not measured effects, and they are used here as the
convention a viewer will recognise.

The measured effect is the baby schema: a large head, large eyes and a
small chin make a face read as cute, and Glocker et al. found that
infant faces with more of these features were rated cuter and raised the
motivation to care for them ("Baby schema in infant faces induces
cuteness perception and motivation for caretaking in adults", *Ethology*
115, 2009, [doi:10.1111/j.1439-0310.2008.01603.x](https://doi.org/10.1111/j.1439-0310.2008.01603.x)).
A cartoon head is therefore large for the picture, and its eyes are about
a fifth of the head's width each. The Walt Disney Family Museum notes that
early Mickey Mouse gained "a greater range of facial expression" when his
eyes became small black ovals
([waltdisney.org](https://www.waltdisney.org/blog/evolution-mickey-mouse)):
expression lives in a few cells of eye and brow.

#### What the example portraits do

Both examples are about 13 to 16 cells wide and 24 tall, and are drawn as
1.1 describes. Their faces are built from a handful of 45° halves:

- **Eyes** are two or three cells each: a white triangle, an iris
  triangle beside it towards the nose, a dark lash wedge above and, in
  one, a red triangle below. The far eye of the turned head is narrower.
- **Hair** is locks of steep stretched wedges (1:2 and 1:3) meeting in
  points, which is where most of the portraits' steep wedges are.
- **The face's edge** runs at 2:1 at the jaw and at 45° at the chin; a
  mouth is one split box.
- **The figure is not centred.** In 22-37-12 the face's middle is at 0.35
  of the width and in the upper third, the head turned three-quarters, a
  hand at the chin, the figure cropped at the waist and at the right edge.
  In 22-37-39 the head is near the top and right of the middle, an arm is
  raised across the picture, and a star fills the lower right corner.
- **The background is simple but not empty:** flat blue with white
  streaks of light at 45° in one corner, or a wall of panels in two
  tones.

#### What the first sketch showed

Nine characters were drawn flat at 18 by 22, 34 by 44 and 68 by 88. At 18
by 22 every character is told apart by its headwear's silhouette and its
colours alone: the astronaut's ring, the robot's antenna and bolts, the
pirate's tricorn and patch, the viking's horns. At 34 by 44 the brows
drawn as 45° cuts gave the determined faces their look. Two faults: the
head was placed too high for tall headwear (the wizard's hat ran off the
top), and a background of diagonal stripes made most of the cut cells for
no gain in the character. The user's judgement added a third: all nine
had one composition.

#### What the second sketch showed

Four portraits at 34 by 44, drawn by the method of 2.3 outside the repo,
each with a different composition: a pirate a third from the right,
turned left, at half length with a raised cutlass, before a ship's mast
and sail; an astronaut in the middle, head on, head and shoulders, before
a ringed planet and stars; a wizard a third from the left, turned right,
close up with his hat cropped by the frame, before a tower window with
the moon and a shelf of books; a ninja a third from the right, turned
left, head and shoulders, before rooftops and the moon. Triangles were
51% to 66% of the bricks on colour edges, 239 to 344 bricks each. Over 12
seeds of one character the composition rule gave all three places, all
three turns and all three scales, in 9 different combinations.

#### Flat picture or low-relief bust

A relief bust would build the head as a height field 2 to 6 cells deep
and fit it cell by cell, with slopes at cheeks and brow. In that case a
cell on the cheek's slope is a ramp in depth, and cannot also be split in
the picture plane: the brows, the hat brim and the visor streak lose their
sloped edges wherever they lie on a slope. The flat picture uses the
split box for exactly the features that carry expression. It is also one
cell deep, so it hangs as today's portraits do. The recommendation is
flat, with a relief tick as open question 2.

#### Which characters are distinct

| Character | Shape family | What identifies it at 18 by 22 | Kept or dropped |
|---|---|---|---|
| Astronaut | round | a white ring of helmet round the face, a tinted visor rim | kept |
| Robot | square | a square metal head, glowing square eyes, antenna, bolts | kept |
| Cyborg | square | half the face a metal plate, one red lens | kept: asymmetric, unlike the robot |
| Ninja | round | a dark hood with an eye band, headband tails at a slope | kept |
| Pirate | square jaw | tricorn or bandana by seed, eyepatch, beard | kept |
| Knight | square | a great helm with an eye slit and breaths, a plume | kept |
| Wizard | triangle | a tall pointed hat leaning over, a long white beard | kept |
| Viking | wide square | a round helmet, horns out at a slope, a big beard | kept |
| Cowboy | square jaw | a wide brim with a dented crown, a bandana at the neck | kept |
| Alien | inverted triangle | green, a wide cranium and narrow chin, big dark eyes, antennae | kept |
| Chef | round | a tall white toque, a curled moustache, a neckerchief | kept |
| Mummy | round | bandage stripes across the face at a slope, one eye showing | kept from 24 wide; below that the stripes are noise, so it shows as a pale head with one eye |
| Sitter | any | today's portrait: hair styles, glasses, hat, beard | kept for old saves and for the Victorian mansion's walls |
| Witch | triangle | the wizard's hat | dropped: the Wizard with long hair and no beard, by seed |
| Samurai | square | a helmet with a crest | dropped: at 34 wide it is the knight with another crest |
| Diver | round | a round helmet with a window | dropped: the astronaut's ring |
| Explorer | square | a pith helmet | dropped: a brimmed hat like the cowboy's below 40 cells |
| Firefighter | square | a helmet with a long brim | dropped: the cowboy's silhouette below 40 cells |
| Caped hero | any | a mask and cape | dropped: a domino mask and cape lead too easily to a known character |

Every character is generic costume vocabulary. No character copies a
known character's signature combination of shape and colour, and no
emblem or logo is drawn. The colour sets are chosen so that no set
matches a well-known character's scheme (a red and gold suit of armour, a
black helmet with a breathing grille, a yellow body in blue overalls).
This is checked by eye when the sets are written; it cannot be a test.

### 2.2 Data model

```rust
// proposed: added to furniture::settings::Look
pub character: Option<Character>,
pub expression: Option<Expression>,

// proposed: core/src/furniture/portrait.rs
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Character { Alien, Astronaut, Chef, Cowboy, Cyborg, Knight, Mummy, Ninja, Pirate, Robot, Sitter, Viking, Wizard }
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Expression { Cheeky, Determined, Happy, Surprised }

/// How a portrait is laid out: drawn from the seed, not saved
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
struct Composition {
    /// where the head's middle stands across: a third, a half, two thirds of the width
    place: Place,
    turn: Turn,
    scale: Scale,
    scene: Scene,
}
enum Place { Left, Middle, Right }
enum Turn { Left, Ahead, Right }
/// a close-up cropped by the frame, head and shoulders, or half the body with arms and a prop
enum Scale { Close, Bust, Half }
enum Scene { Plain, Pattern, Deck, Space, Tower, Rooftops, Workshop, Kitchen, Saloon, Forest, Castle, Tomb }

/// what a character is drawn from: a table with one row per character
struct Design {
    head: HeadShape,
    /// the head's height over its width
    tall: f64,
    /// the share of the picture's height kept above the head for headwear, at each scale
    headroom: [f64; 3],
    eyes: Eyes,
    /// which parts of the face the costume covers: none, below the eyes, all but an eye band, all
    covered: Cover,
    /// the scenes that suit it, of which the seed picks one; the first is used under 24 wide
    scenes: &'static [Scene],
    /// the prop held at half length (a cutlass, a staff, a ladle), or none
    prop: Option<Prop>,
    /// the costume's drawing: headwear, face pieces, neck and shoulders, as patches
    costume: fn(&Head, &Composition, &mut Vec<Patch>),
}
enum HeadShape { Round, Square, Down, Up }   // superellipse 2, 5; wider at the top; wider at the jaw
enum Eyes { Cartoon, Led, Lens, Almond }      // white and iris; glowing squares; a lens; dark slanted
```

The head's size for each scale is a share of the picture's width:

| Scale | Half the head's width | Head's middle, from the bottom |
|---|---|---|
| Close | 0.36 | 0.52 of the height, the top cropped where the headwear needs more room |
| Bust | 0.26 | 0.62 |
| Half | 0.19 | 0.70 |

The colour numbers by role, from `FIRST`: two of background, four skins
and their four shades, three hair colours, eye white, iris, lash, mouth,
teeth, two costume colours, trim, two metals, glow, accent, and four for the
scene. That is 29 roles, numbers 3 to 31, inside 32. Each character has
two hand-made sets in paint.rs (`"pirate portrait"`), and the seed picks
among the four skins and three hairs as it does today.

The panel shows **Character** (Random first, then alphabetical),
**Expression**, **Colours**, the sizes with the **Canvas** and **Shape**
presets of 1.2 (Portrait shape first), and the mount tick. The
composition has no control of its own: a player who wants another one
changes the seed (open question 4). A save from before has `choice` 1 to
4 for Wears (Nothing, Glasses, A hat, A beard) and reads as the Sitter
with that choice, so old portraits keep their look as nearly as the
Sitter's code keeps today's `portrait` function.

### 2.3 Generation algorithm

1. **Composition,** drawn first and in one fixed order: place, turn,
   scale, scene, each uniform over its values. Two rules then apply. A
   head off the middle and turned is turned towards the wider part of the
   picture, so that it looks into it and not out of the frame. Under 24
   cells wide the scale is Bust and the scene the design's first, since
   a close-up of 18 cells crops away the headwear that tells the
   character, and a half-length figure has two-cell hands.
2. **The head's outline** is a polygon of 20 corners round the head's
   middle. Its lower half is drawn in towards the middle line, by
   $`0.35`$ of its width at the chin, to make the jaw (more for Down, none
   for Up). Turned, its far half is foreshortened to $`0.75`$ of its
   width and the whole moves $`0.08`$ of the half width towards the turn.
   The corners are then made an `Outline` by `snap` (1.3, step 3). Head on
   and with `Square` or `Round`, the outline is its own mirror image,
   measured from the middle line as today's `off` does.
3. **Seed choices,** drawn after the composition in one fixed order:
   skin, hair, costume set, the character's own variant (pirate: tricorn
   or bandana; robot: antenna, dish or none; alien: 0 to 3 antennae;
   wizard: hat leaning left or right; knight: plume colour; cyborg: which
   half), and an expression when `Look` leaves it Random.
4. **The face,** as patches, in this order: the shaded side (the part of
   the outline more than $`0.35`$ of the half width to the side away from
   the light, in the skin's shade), eyes, brows, nose, mouth. The face's
   middle line moves $`0.25`$ of the half width towards the turn. Each
   eye is a lozenge of white a fifth of the head wide, an iris triangle on
   its inner half, moved towards the turn, and a lash wedge above; the far
   eye of a turned head is $`0.7`$ as wide. Under 24 cells wide an eye is
   an iris lozenge only. Brows (from 24 wide) are thin wedges whose slope
   gives the expression: Determined slopes down towards the nose at 45°,
   Surprised is raised by half an eye, Happy is two short wedges meeting
   in an arch, Cheeky has one brow down over a wink. The nose is a small
   wedge pointing the way the head turns. The mouth is a split box whose
   ends turn up (Happy, with teeth from 34 wide), a lozenge (Surprised), a
   one-sided wedge (Determined, a smirk), or a wider box with the tongue
   (Cheeky). It turns up in every expression but Surprised, for the reason
   the comment on `portrait` gives: at this size a straight mouth reads as
   displeased.
5. **The costume** is drawn over the face and round it: headwear, face
   pieces (patch, visor, mask, plate, bandages), beard, neckwear,
   shoulders. Its patches are drawn in the head's own frame and so turn
   with it: a tricorn's far wing is foreshortened as the far cheek is. A
   design with `covered` set to all (the knight) draws no face.
6. **The body.** Shoulders are a trapezoid from the foot of the picture to
   the neck, its far side $`0.75`$ as wide when turned. At Half scale the
   near arm is drawn raised or bent, and the design's prop is held in it
   or shown over the far shoulder.
7. **The scene** is drawn first, behind everything, from its own few
   objects: a deck has the sea's horizon, a mast and a sail placed on the
   side away from the head; space has a ringed planet in the far upper
   corner and stars as lozenges; a tower room has a window with the moon
   and a shelf of books at the foot; rooftops have gables against the
   dusk and a moon. Plain is one colour with a band of light at 45° in a
   corner, as in the example; Pattern is today's per-character pattern.
   The scene's largest object sits on the side away from the head, so
   that the two balance.
8. **Laying** is Part 1's (1.3, steps 4, 6 and 7): label map, split boxes,
   rectangles.

### 2.4 Existing modules to reuse

| Module | What is reused |
|---|---|
| [furniture/pictures.rs](../../core/src/furniture/pictures.rs) | `picture`, the mirror measure `off`, today's `portrait` as the Sitter |
| `core/src/lattice.rs` (new, Part 1) | `snap`, the label map, the laying pass |
| [fit_planar.rs](../../core/src/fit_planar.rs) | `fit_outline` (Part 1) for round headwear such as the astronaut's helmet at 48 wide and over |
| [pattern.rs](../../core/src/pattern.rs) | `joined`, `Numbers` |
| [editor/src/paint.rs](../../editor/src/paint.rs) | `palettes`, `furniture_palette_names` |

### 2.5 How detail scales with size

By the inner width (a portrait is taller than wide):

| Inner width | What appears |
|---|---|
| under 12 | head and headwear silhouette, an iris cell per eye, the character's colours; Bust, first scene |
| 12 to 23 | a mouth, headwear details (horns, antenna, brim), eyepatch, beard; Bust, first scene |
| 24 to 47 | every composition; eye whites with irises that turn, brows with the expression, teeth, nose, costume trim, the mummy's bandages; the scene's main objects |
| 48 to 95 | a pale facet of light in each eye, eyelids on Cheeky, a blush, hair in locks of steep wedges, beard texture, patterned headwear (stars on the hat, rivets on the helm); the scene's details (rigging, books' spines, a second planet) |
| 96 and over | a second tone of shading on the costume, hands with fingers at Half scale |

### 2.6 Test plan

1. **Mirror image.** For every character with a symmetric design, with
   the turn Ahead, the place Middle and the expression Happy or
   Surprised, the cell map of the figure (scene left out) is its own
   mirror image at 18, 34 and 68 cells wide.
2. **Characters differ.** At 18 by 22 and at 34 by 44, with one fixed
   composition, the role maps of every pair of characters differ in at
   least 20% of cells, and the silhouettes (cells that are not scene) of
   every pair differ in at least 8%.
3. **Expressions differ.** At 34 by 44, for each character with a face,
   the four expressions' maps differ pairwise in at least 6 cells.
4. **Placements spread.** Over seeds 1 to 12 of each character at 34 by
   44, the head's middle falls in all three thirds of the width, at least
   two turns and at least two scales appear, and at least 6 of the 12
   compositions differ. Over 50 seeds every value of place, turn and scale
   appears at least 8 times, and every scene of the character's list at
   least once. (The sketch's rule gives 9 different compositions in 12
   seeds.)
5. **It looks into the picture.** For every seed whose head is off the
   middle and turned, the turn is towards the wider side.
6. **Triangles on colour edges.** At 34 by 44, over the 12 seeds of test
   4, at least 60% of the bricks with a colour edge are wedges, and there
   is no staircase (1.6, tests 6 and 7). The sketch gives 51% to 66%.
7. **Brows are sloped.** At 34 by 44, Determined gives at least two split
   boxes in each brow for every character whose brows show.
8. **Seeds vary within a character.** 50 seeds give at least 6 different
   combinations of skin, hair, costume set and variant.
9. **Small and odd sizes.** Every character draws at 3 by 3 up to 200 by
   260 without panicking, within its 29 colour numbers.
10. **Old saves.** A portrait with `choice` 1 to 4 reads as the Sitter
    with that choice, and draws the same tiles as today's `portrait` for
    five pinned seeds.

### 2.7 Open questions

1. Is the list of twelve new characters right, and should the Sitter
   stay in the list or be kept only for old saves and the mansion?
2. Is a low-relief bust wanted as a tick, accepting that brows and brims
   on the head's slopes lose their sloped edges?
3. Should the hands and a prop also show at Bust scale from 96 cells
   wide?
4. Should the composition be choosable (a **Pose** drop-down with place,
   turn and scale), or stay with the seed as the paintings' composition
   does?
5. The examples are 13 to 16 cells wide, under the 24 at which 2.5 lets
   the composition vary. Should small portraits vary too, at the cost of
   headwear cropped away?

---

## Part 3. Statue

> **Dropped on 2026-11-18 by the user.** A statue is made from a prompt by
> the mesh model instead (README, "Paintings and statues from prompts").
> The research below is kept for its notes on what reads at brick scale.

### 3.1 Research summary

#### Poses from sculpture and heraldry

- **Contrapposto.** The standing figure with its weight on one leg, the
  hips and shoulders tilted opposite ways, of Polykleitos's *Doryphoros*,
  about 450 to 440 BCE ([Smarthistory, "Contrapposto
  explained"](https://smarthistory.org/contrapposto);
  [Doryphoros](https://en.wikipedia.org/wiki/Doryphoros)). The
  *Doryphoros* held a spear, which is the Staff pose here.
- **The seated thinker.** Rodin's *The Thinker*: seated on a rock, leaning
  forward, chin on the back of the right hand, that elbow on the left knee
  ([National Gallery of Art](https://www.nga.gov/artworks/1005-thinker-le-penseur)).
- **The rider.** The Capitoline *Marcus Aurelius*: the horse raises its
  right foreleg, the rider's right arm is raised to shoulder height with
  the hand open ([Smarthistory](https://smarthistory.org/equestrian-sculpture-of-marcus-aurelius)).
- **The lion's attitudes** in heraldry
  ([Attitude (heraldry)](https://en.wikipedia.org/wiki/Attitude_(heraldry))):
  rampant (rearing on the hind legs, forepaws raised), passant (walking,
  the right forepaw raised), statant (standing, all four feet down),
  salient (leaping, hind legs together on the ground, forelegs together in
  the air), sejant (sitting on the haunches, forepaws down), couchant
  (lying with the head raised), dormant (lying with the head down).
  Landseer's lions at the foot of Nelson's Column are couchant; the first
  idea of standing lions was changed to couchant
  ([Country Life](https://www.countrylife.co.uk/luxury/art-and-antiques/in-focus-the-lions-of-trafalgar-square-by-sir-edwin-landseer-243115)).

#### Material

Bronze weathers to a green patina. On the Statue of Liberty's copper skin
the patina is mostly brochantite, a basic copper sulphate, by X-ray
diffraction ([Powder Diffraction](https://cambridge.org/core/journals/powder-diffraction/article/an-xray-diffraction-analysis-of-the-patina-of-the-statue-of-liberty/9982128651B7D8B545D7869FA1C745D9)).
Patina is matte, so a weathered statue is written in the game's plastic
material and not its metal. Bright bronze and gilding are shiny and are
written as metal, as a dressed pine's baubles are (`Stuff::Metal`,
`brdb::assets::materials::METALLIC` in [brz.rs](../../editor/src/brz.rs)).

#### Solids from a skeleton

Each limb is a round cone, the solid a ball sweeps as it moves from one
joint to the next and its radius changes, whose distance is exact
([Quilez, distance functions](https://iquilezles.org/articles/distfunctions/)).
The tree already has it (`Shape::Cone` in [tree.rs](../../core/src/tree.rs)).
Limbs are joined by the quadratic smooth minimum that
[blend.rs](../../core/src/blend.rs) uses for joined forms (`smooth_min`;
[Quilez, smooth minimum](https://iquilezles.org/articles/smin/)), which
fills the crease where a limb meets the body with a fillet, as muscle and
cloth do.

#### What the sketch measured

The sketch built each subject and pose from such parts on the cell grid
at 40 and 120 cells tall and compared every pair of poses of a subject by
how many cells are in one and not the other over cells in either (by
cells), and by the same measure on the front and side outlines, taking
the larger (by outline). The two heights gave the same numbers within
0.01, so the measure depends on the pose and not on the size.

| Subject | Pair of poses | By cells | By outline | Verdict |
|---|---|---|---|---|
| Bust | frontal / turned 45° | 0.04 | 0.03 | not distinct: a round head turned changes little |
| Bust | frontal / bowed | 0.14 | 0.16 | distinct, barely |
| Figure | contrapposto / arm raised | 0.15 | 0.17 | distinct |
| Figure | contrapposto / staff | 0.13 | 0.20 | distinct by the staff's outline |
| Figure | arm raised / staff | 0.16 | 0.26 | distinct |
| Figure | any standing / thinker | 0.91 | 0.80 | distinct |
| Figure | any standing / striding | 0.52 | 0.53 | distinct |
| Angel | praying / heralding / kneeling | 0.52 to 0.75 | 0.45 to 0.60 | distinct |
| Rider | standing / walking | 0.04 | 0.05 | not distinct: one raised foreleg |
| Rider | walking / rearing / galloping | 0.64 to 0.66 | 0.60 to 0.62 | distinct |
| Lion | couchant / sejant / rampant / passant | 0.73 to 0.98 | 0.61 to 0.91 | distinct |

A pose is kept when it differs from every other pose of its subject by at
least 0.15 by outline. A raised forepaw or a turned head alone does not
reach it. The outline counts more than the cells, because a staff one
cell thick is a small volume and a large part of what a viewer sees.

Mirror symmetry measured on the sketch, across the subject's own middle
plane: Bust frontal and bowed 1.000; Angel praying 1.000; Lion couchant
0.986 and sejant 0.983 (the tail lies to one side).

The sketch also showed two faults that the design avoids. Feathers joined
by the smooth minimum melted into one smooth disc, so feathers are joined
by the plain minimum. A mane made of one ellipsoid read as a ball; a mane
is a ring of tufts.

#### Final list of subjects and poses

| Subject | Poses (pose slider) | Dropped, and why |
|---|---|---|
| Bust | Frontal, Bowed | Turned: 0.03 from Frontal. Chin raised: the mirror of Bowed in angle, and under 0.15 from Frontal by the same measure as Bowed is just over it; measure before adding. |
| Figure | Contrapposto, Arm raised (with a torch), Staff, Thinker, Striding | Pointing: the Arm raised with the arm level, under 0.1 from it. Arms crossed: under 0.1 from Contrapposto in outline. |
| Angel | Praying (wings folded), Heralding (wings spread, a trumpet), Kneeling | Flying: needs a support that hides the pose at brick scale. |
| Rider | Walking, Rearing, Galloping | Standing: 0.04 from Walking. |
| Lion | Couchant, Sejant, Rampant, Passant | Statant: Passant with the paw down, as Standing is to Walking for the horse. Salient: Rampant with the hind legs together and the body more level; only the spread of the hind legs differs at brick scale. Dormant: Couchant with the head lowered by about a head's height, a few cells at 40 cells long. |

Candidate subjects dropped: a horse alone (the Rider without its rider),
a sphinx (a couchant lion with another head, the same outline), an eagle
displayed (feathered plates two cells thick at 40 cells across, fragile
and thin; open question 3), and a seated figure as its own subject (it is
the Thinker pose).

### 3.2 Data model

```rust
// proposed: core/src/statue.rs
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Subject { Bust, Figure, Angel, Rider, Lion }

/// the poses of each subject, in slider order; a pose is an index into its subject's row
pub const POSES: [(Subject, &[&str]); 5] = [
    (Subject::Bust, &["frontal", "bowed"]),
    (Subject::Figure, &["contrapposto", "arm raised", "staff", "thinker", "striding"]),
    (Subject::Angel, &["praying", "heralding", "kneeling"]),
    (Subject::Rider, &["walking", "rearing", "galloping"]),
    (Subject::Lion, &["couchant", "sejant", "rampant", "passant"]),
];

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Material { Bronze, Gilt, Marble, Stone, Verdigris }

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Plinth { None, Block, Pedestal }

/// proposed: a statue's settings, kept in `Spec::statue`
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Statue {
    pub subject: Subject,
    pub pose: u8,
    pub material: Material,
    pub plinth: Plinth,
    /// proportions within a few per cent, the side a gesture is made with, hair, the mane's tufts
    pub seed: u64,
}

/// one joint of a skeleton, named so that poses can be written as tables
struct Joint { name: &'static str, at: [f64; 3] }
/// a part: a round cone between two joints, or an ellipsoid at one, with its radii, the colour number it takes, and whether it joins by the smooth minimum or the plain one
struct Part { shape: Shape, shade: u8, smooth: bool, from: u8 }
```

A pose is a hard-coded table of joint positions in the subject's own
unit (the figure's height is 1), as the user asked: no inverse kinematics
and no physics. The parts list is shared by every pose of a subject and
refers to joints by name, so a new pose is a new table of about 20 points.
Seed variation turns the head and the free arm by up to 10 degrees with a
rational rotation, $`(\frac{1 - t^2}{1 + t^2}, \frac{2t}{1 + t^2})`$ for
$`t`$ from the seed, which needs no sine and is the same on every
machine, and mirrors a gesture to the other side on half the seeds.

`Form::Statue` takes one point, the middle of the foot of the plinth (or
of the statue with no plinth). `rise` is the statue's height without the
plinth, 60 cells by default (twice the height of a figure in the game, a
monument's size), from 12 to `MAX_SPAN`. [spec.rs](../../core/src/spec.rs)
`Spec` gains `pub statue: crate::statue::Statue`, and
[report.rs](../../core/src/report.rs) one line,
`statue = figure,contrapposto,bronze,pedestal,7`. The editor's `FORMS`
gains "Statue". Its panel has two sliders with named stops, as the user
decided: **Subject** (0 to 4) and **Pose** (0 to one less than the
subject's count, its label the pose's name, reset to 0 when the subject
changes), then **Height**, **Material** and **Plinth** drop-downs and the
seed.

The colour numbers in `Built::shades`: 0 the body, 1 recesses, 2 raised
and upward faces, 3 the plinth, 4 the plinth's mouldings, 5 drapery or
the mane (a second tone), 6 veins of marble. [brz.rs](../../editor/src/brz.rs)
gains `statue_stuff(spec)`, as `furniture_stuff` reads furniture: with
Bronze or Gilt, numbers 0, 1, 2 and 5 are `Stuff::Metal`; everything else
is solid plastic. [paint.rs](../../editor/src/paint.rs) gains a set per
material (`"bronze statue"` and so on), each giving the plinth a stone.

| Material | Body | Recess | Raised | In the game |
|---|---|---|---|---|
| Stone | grey | darker grey | pale grey | plastic |
| Marble | white | pale grey | white | plastic; number 6 a grey vein |
| Bronze | dark brown-gold | near black | gold-brown | metal |
| Gilt | gold | dark gold | pale gold | metal |
| Verdigris | blue-green | dark bronze (the metal showing in creases) | pale green (rain-washed tops) | plastic |

### 3.3 Generation algorithm

1. **The skeleton.** Take the subject's parts and the pose's joints,
   apply the seed's proportions and turns, and scale by `rise`.
2. **Parts by size.** Each part has a `from` level (3.5); parts above the
   statue's level are left out. Every remaining radius is raised to at
   least 0.75 cell, because a part thinner than that falls between cell
   middles and leaves a gap or a separate piece (the staff and trumpet at
   20 cells).
3. **The solid.** The parts are filed in a bucket grid as a tree's are
   (`Model` in [tree.rs](../../core/src/tree.rs), `BUCKET`, `NEAR`). At a
   place, the parts listed in its bucket are combined: smooth parts by
   `blend::smooth_min` with $`k`$ = 0.02 of the height (2.4 cells at 120,
   at least 1 cell), plain parts by the minimum. The smooth minimum is
   applied pairwise in the parts' fixed order, so its result is the same
   at every place that lists the same parts. Its value can be below the
   plain minimum by at most $`k/4`$, and a test checks that it never
   claims the surface further off than it is (3.6, test 9), which the
   fitter's skipping of far cells trusts.
4. **Recesses and folds.** Drapery folds are capsules laid down a robe and
   joined by the smooth minimum as ridges, every 4 cells round the robe;
   eye sockets and the mouth's line are small balls taken out with the
   plain `Without`. The two are chosen by what survives: a ridge one cell
   proud is laid as ramps either side by the fitter, while a groove one
   cell wide fills in.
5. **Fitting.** `fit_volume` with `stretch: true`, at brick size 1 whatever
   the budget, as a tree is, and at the finest size within the limit on
   cells when too large (`build_upright`).
6. **Colour.** Each brick takes the shade of the part nearest its middle,
   as `Model::colour` does for trees, and then: a brick whose outward
   normal (the field's gradient by central differences) points up more
   than 45 degrees takes 2; a brick where the field 2 cells out along the
   normal is under 1.5 cells (something else is near: a crease, an
   armpit, between the lion's legs) takes 1. Marble's veins are bands of
   a sum of two triangle waves across the statue, $`\lvert w(p \cdot a / P) + 0.3\,w(p \cdot b / P)\rvert < \epsilon`$,
   with $`w`$ the triangle wave of pictures.rs.
7. **The plinth.** Block is a box 15% of the statue's height, its plan the
   statue's footprint grown by a tenth on each side, with a one-cell
   chamfered top and foot (`fit_stack::grow`). Pedestal is the pedestal of
   [architecture.md §1.3](architecture.md#13-generation-algorithm), a
   third of the statue's height, square in plan with base and cornice
   mouldings, laid by the pillar module's code for its pedestal part. The
   statue's foot stands on the plinth's top cell, overlapping it by one
   cell, and the statue's bricks give up any cell the plinth holds.
   Plinths are laid exactly and not fitted, so their faces are flat.
8. **One piece.** The bricks are checked as one connected piece; a part
   that has come apart (a trumpet at a small size) is grown by half a cell
   and refitted locally, or left out with a note in the panel if it still
   stands apart.

The parts per subject, in the sketch's terms: the figure is two
ellipsoids for ribcage and hips, a waist cone, a neck, an ellipsoid head
with a nose and brow, and arms and legs of two cones each with hands and
feet (21 parts at its least, about 120 with fingers, toes, hair curls and
folds). The angel is the figure with a robe cone and two wings of 6 to 30
feathers. The rider is a horse of 3 ellipsoids, a neck and head, four
two-cone legs and a tail, with a seated figure astride (about 60 parts).
Rearing has the tail reaching the plinth as a third point of support;
Galloping stands on a rock under the belly, as such bronzes do, so that
the statue is one piece with its plinth. The lion is a body cone, shoulder
and hip ellipsoids, a head and muzzle, four three-joint legs with paws, a
tail of three cones with a tuft, and a mane of 8 to 24 tufts (round cones
pointing out from the neck).

### 3.4 Existing modules to reuse

| Module | What is reused |
|---|---|
| [tree.rs](../../core/src/tree.rs) | `Shape::Cone` and `Shape::Blob` (exact round cone and ellipsoid), the bucket grid of `Model`, `Model::colour` for shading bricks by part; these move to a shared module both use |
| [blend.rs](../../core/src/blend.rs) | `smooth_min` |
| [sdf.rs](../../core/src/sdf.rs) | `Field` gains `Statue(Arc<statue::Model>)` beside `Field::Tree`; `Field::Without` for sockets |
| [fit_volume.rs](../../core/src/fit_volume.rs) | `fit_volume` with `stretch_ramps` |
| [spec.rs](../../core/src/spec.rs) | `fit` (the `Solid::Volume` arm with `Field::Statue` coloured as `Field::Tree` is), `check_size`, `build_upright`, `symmetrise` for the symmetric poses |
| `pillar.rs` (architecture.md) | the pedestal part |
| [fit_stack.rs](../../core/src/fit_stack.rs) | `grow` for the Block's chamfers |
| [pattern.rs](../../core/src/pattern.rs) | `pieces` for the one-piece check, `Numbers` |
| [editor/src/brz.rs](../../editor/src/brz.rs) | `Stuff::Metal`, the `furniture_stuff` pattern for `statue_stuff` |

### 3.5 How detail scales with size

By the statue's height (for the lion and the rider the same height
slider; their levels are reached at the same heights, since a lion 40
tall has a head about as large as a figure's at 40):

| Level | Height | What appears |
|---|---|---|
| 0 | under 20 | the pose's silhouette: torso, limbs as single cones, a ball for the head, a slab for each wing, a ball for the mane; props at least 0.75 cell thick |
| 1 | 20 to 44 | a nose ridge and a hair cap, hands and feet as blocks, the robe, a mane of 8 tufts, wings of two rows of feathers, the horse's mane as a crest |
| 2 | 45 to 89 | the face (brow, eye sockets, nose, mouth line, chin), ears, a thumb on each hand, drapery folds every 4 cells, a mane of 16 tufts, toes on the lion's paws, separate primary feathers, hooves, bridle and saddle cloth |
| 3 | 90 to 179 | fingers (a figure 120 tall has fingers about 0.7 cell in radius, raised to 0.75), toes, hair curls, muscles of chest and knee as ellipsoids, a laurel wreath on the bust, three rows of covert feathers, the mane in two layers of 24 tufts |
| 4 | 180 and over | eyelids and incised pupils, lips, sandal straps, hems of drapery that dip between folds, grooves along the primary feathers |

A level appears when its smallest part is at least 0.75 cell in radius at
that height, the statue's version of the rug's rule that a layer under
five or six tiles broad is all outline.

Time: a tree samples its distance about 100 ns at a time with the bucket
grid, and an oak 110 tall with 3,283 parts fits in 1.1 s on one thread
(docs/algorithm.md, "What is measured"). A statue 120 tall has about 120
parts and a smaller surface than an oak's foliage, so under 1 s on one
thread is the target.

### 3.6 Test plan

1. **Size and bounds.** For every subject and pose at 20, 40, 120 and 300
   tall, the bricks' height without the plinth is `rise` within one cell,
   no brick lies outside the plinth's footprint (or, with no plinth, the
   skeleton's box grown by 2 cells), and the fit's discrepancy is under
   12%.
2. **Mirror image.** Bust Frontal and Bowed, and Angel Praying, built with
   a seed whose turn is zero, are their own mirror image across the middle
   plane after `symmetrise` (every brick has its mirror brick), and before
   it agree in at least 97% of cells. Lion Couchant and Sejant with the
   tail excluded agree in at least 97%.
3. **Poses differ.** For every pair of poses of one subject, at 40 tall,
   the larger of the front and side outline differences is at least 0.15
   (the table of 3.1), and every pair of subjects at least 0.3.
4. **Same seed, same statue.** The brick list's hash for each subject and
   pose at 40 tall equals a pinned value; two seeds give different hashes.
5. **One piece.** `pattern::pieces`, run on the statue and plinth
   together, finds one piece for every subject, pose and material at 20,
   40 and 120 tall.
6. **Detail by size.** The part count rises with the level; at 120 tall a
   Figure has 10 finger parts, and at 40 none; at 45 the lion's mane has
   16 tufts and at 30 it has 8.
7. **Time.** A Figure 120 tall builds in under 1 s on one thread, a Rider
   200 tall in under 3 s.
8. **Material in the file.** Bronze and Gilt statues have at least 95% of
   their body bricks written as `METALLIC`, the plinth as `PLASTIC`; Stone,
   Marble and Verdigris write nothing as metal. Read back from the file,
   as the dressed pine's test in brz.rs does.
9. **The distance never overstates.** At 10,000 random places round a
   Figure and a Lion at 60 tall, the field's value is at most the distance
   to the nearest of 200,000 points sampled on its zero surface plus 0.05
   cell.
10. **Old saves.** A save with no `statue` line reads the default statue,
    and `statue` round-trips through `spec_text` and `parse_spec`.

### 3.7 Open questions

1. Is the slider pair right for the Bust, which has only two poses that
   differ enough? Its pose slider could instead offer dress (bare, draped,
   armoured), which changes the outline more than the head's angle does.
2. Should the Pedestal be the only pillar-module plinth, or should a whole
   column of any order be offered under the statue (a column monument)?
3. Is an eagle wanted as a sixth subject? Its spread wings are plates of
   feathers two cells thick at 40 cells across, which the one-piece rule
   would thicken.
4. Verdigris as a material of its own, or as a weathering amount on Bronze
   that turns more of the upward faces green as it rises?
