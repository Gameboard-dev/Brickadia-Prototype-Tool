# Blueprint: furniture without styles, round bricks, grand pieces and pasted prefabs

This blueprint covers eight pieces of work on furniture and on the bricks
furniture is made of. All lengths are in cells (microbricks). Furniture is
built at about 4 cm to a cell, one and a half times life beside a figure
(the comment on `Furniture::usual_size` in
[furniture.rs](../../core/src/furniture.rs)), so a dining table is 19 cells
tall and a chair's seat 11 cells off the floor. Every real measurement
below is turned into cells at that scale.

| Part | What it adds | Main recommendation |
|---|---|---|
| [0. The kinds there are](#part-0-the-kinds-there-are) | nothing | a one-line note on each of the 27 kinds, for the user's choice of which to keep |
| [1. Round and other non-corner bricks](#part-1-bricks-that-are-not-corner-masks) | `Special`, `Profile`, a catalogue of assets | A second, separate list of bricks beside `CellBrick`, laid only by furniture code that knows a part is round. Every special brick has a microbrick fallback, and a global **Round bricks** tick stays off until the asset names are confirmed in the game. |
| [2. Replacing styles](#part-2-replacing-furniture-styles) | `Look`, a set of per-kind choices | Visible choices (legs, back, handles, top, shade, frame) become per-kind drop-downs whose first entry is **Random**; small choices (weight, overhang, planks, apron) go to the seed. Old saves keep their explicit choices. |
| [3. Bar stool and tables](#part-3-the-bar-stool-and-tables) | `Kind::BarStool`; table **Base**, **Leaves**, **Foot** | A bar stool with a pole, a round seat and a disc or hexagon foot. Tables gain pedestal, trestle and gateleg bases, drop leaves, a tilt-top, Victorian turned legs and a cabriole leg. Refectory and Pembroke are dropped as variants. |
| [4. Grand chandeliers](#part-4-grand-chandeliers) | **Design** on `Kind::Chandelier` | Five designs: Brass, Georgian, Maria Theresa, Basket, Gasolier. Glass drops written as the game's glass. Done in phase 8, without Brass. |
| [5. Four-poster beds](#part-5-four-poster-beds) | `Kind::FourPoster` | Four designs: Elizabethan, Full tester, Half tester, Canopy. Georgian and Victorian full testers are one design with a **Posts** setting. Done in phase 8. |
| [6. Stained-glass (Tiffany) lamp](#part-6-the-stained-glass-tiffany-lamp) | `Kind::Tiffany` | Three shade forms (Cone, Dome, Irregular) and three glazings (Geometric, Dragonfly, Wisteria), drawn on the unrolled shade and cut along lathe bricks. Done in phase 8, drawn as cells. |
| [7. Prefab paste](#part-7-prefab-paste-and-the-missing-brick-registry) | `Form::Pasted`, `PasteError`, `missing-bricks.txt` | Any Brickadia prefab pastes as a frozen group of bricks that can be moved, turned and repainted. Unknown assets are dropped, named in one message, and added to a sorted list in `Documents/brickloft/`. |
| [9. The staircase](#part-9-the-staircase) | `Kind::Staircase` | Straight, dog-leg, L-shaped and spiral, the spiral the straight stair twisted round a post; balusters, a rail and newels. Done in phase 8. |
| [8. The barrel](#part-8-the-barrel) | `Kind::Barrel`, half-cell nudges | The user's example rebuilt by rule: staves with a bevelled chime, hoops and rims half a cell proud, heads set half a cell in. From 15 cells across the staves bulge in stretched wedges, and the hoops grow from one pair to three. A bung from 12 across, and a tick to lay it on its side. |

Agent B's blueprint (`docs/plan/plants.md`) moves the potted plant, the
hanging basket, the window box and the trellis out of Furniture; they are
not designed here. Where this blueprint disagrees with
[removals.md](removals.md) or [architecture.md](architecture.md), the
section says so and why.

---

## Part 0. The kinds there are

> **Decided on 2026-11-17.** Armchair, Coffee table, Sideboard, Kitchen
> cabinet, Floor lamp (merged into one Lamp), Pendant, Stool and Candlestick
> go; the stained-glass window becomes a furniture kind. The README's
> "Decisions at the end of phase 1" gives the reasons. The table below is
> the state before that decision.

The user decides which kinds to keep. This list gives what each kind is
today, what it shares with another kind, and whether the Victorian mansion
would use it. "Mansion" means a room of a Victorian house would normally
hold one; the mansion blueprint is still to be written after the interview.

| Kind | Group | What it is today | Mansion |
|---|---|---|---|
| Bookcase | Storage | the first kind, with its own settings; books, piles, leaning books, ornaments. Kept. | yes: library, study |
| Cupboard | Storage | a solid body with doors in front, a drawer row if ticked; a wardrobe at full height | yes: wardrobe in bedrooms |
| Chest of drawers | Storage | the cupboard code with drawers one above another | yes: bedrooms |
| Sideboard | Storage | the cupboard code, doors and a column of drawers | yes: dining room |
| Kitchen cabinet | Storage | modern fitted units under a worktop | doubtful: a Victorian kitchen has a dresser and a table, not fitted units |
| Dining table | Tables | top on legs, trestle or pedestal | yes |
| Coffee table | Tables | low table, optional shelf | doubtful: the coffee table is a twentieth-century form; a Victorian parlour had occasional tables, which the side table covers |
| Side table | Tables | small table, optional drawer | yes: parlour, bedrooms |
| Desk | Tables | top on a pedestal of drawers and legs | yes: study |
| Chair | Seating | board on legs with a back; arms if ticked | yes |
| Armchair | Seating | the sofa code with one seat | yes; but an armchair is a sofa with **Seats** 1, so the kind could go and the sofa keep a count of 1 |
| Stool | Seating | low seat on four legs | yes: piano stool, dressing stool |
| Bench | Seating | long seat, optional back | yes: hall bench, settle |
| Sofa | Seating | upholstered, seats by count | yes: parlour |
| Table lamp | Lights | base, stem, shade | yes (an oil lamp in period) |
| Floor lamp | Lights | tall stem, shade | yes (a standard lamp) |
| Pendant | Lights | a shade on a rod from the ceiling | yes: hall lantern, kitchen |
| Chandelier | Lights | rod, hub, 2 to 8 arms with candles | yes: grown in Part 4 |
| Wall sconce | Lights | plate, arm, shade | yes |
| Candlestick | Lights | base, knopped stem, one or three candles | yes |
| Bed | Beds | frame, headboard, mattress, pillows, blanket | yes: servants' rooms and plain bedrooms |
| Potted plant, Hanging basket, Window box, Trellis | Plants in pots | move to the Plant form (agent B) | yes, as plants |
| Framed painting | Pictures | three subjects today; the paintings blueprint replaces them | yes |
| Framed portrait | Pictures | cartoon head and shoulders | yes |
| Bar stool (new, Part 3) | Seating | pole, round seat, footring | no: a Victorian house has no bar; it is wanted for other builds |
| Four-poster bed (new, Part 5) | Beds | posts, tester, curtains | yes: principal bedrooms |
| Tiffany lamp (new, Part 6) | Lights | leaded glass shade on a bronze base | yes, late Victorian rooms: Tiffany Studios lamps date from about 1900 |
| Barrel (new, Part 8) | Storage | staves, hoops and two heads, standing or on its side | yes: cellar, kitchen, stable yard |

Two kinds overlap in code and in what they make. The armchair is the sofa
with one seat (`seating::sofa` takes `Kind::Armchair` only to set the
count to 1). The coffee table and the side table are one function
(`tables::table`) with different starting sizes and one different tick. In
both pairs the only loss in dropping a kind is a menu entry and a starting
size.

---

## Part 1. Bricks that are not corner masks

> **Done on 2026-11-18** (the bricks phase, branch `bricks`). What was
> built differs from this design in five ways.
>
> - A `CellBrick` carries a byte `special` beside its mask, in place of
>   the separate `specials` list
>   ([core/src/special.rs](../../core/src/special.rs) says why: no
>   pipeline can drop them by forgetting a second list). Its mask is then
>   the full cube.
> - The catalogue is the bricks the user placed: the pole, four round
>   bricks, eight octagonal pieces and two rounded microbricks. The cone, the 4x4 round brick, `BP_RoundPlate` and
>   `PB_RoundedCap` are not in it. There is no `confirmed` flag and no
>   **Round bricks** tick: the user confirmed the names.
> - A brick stores its piece and which of the 24 orientations turns it,
>   in place of a profile and an axis: the octagonal elbow and T can lie
>   24 ways. Its look is worked out from the orientation.
> - No fallback is needed. A pole is any size, so every round part is a
>   pole where no fixed brick fits it. A round top or foot that is
>   oval, or wider than a brick may be long, is still the octagon of
>   `parts::octagon`.
> - A join treats each as its box, cut into cubes where another form
>   reaches into the box. Their distance function is their true shape
>   (`Special::distance`), so a join's fillet follows the round surface.
>
> The exporter writes each piece's asset, size and orientation;
> the editor draws each, with its curve at the game's number of sides,
> and so do the picture examples; blends and stripes leave them whole;
> paste reads them back; the panel, the report and MCP's `get_workspace`
> (`round_bricks`) count them. The coffee table's legs are poles, dining,
> coffee and side tables offer **Round** legs, a pedestal's column is a pole and its
> foot a round slab, and a lamp's stem is a pole. The bar stool of Part
> 3 is built in its first form: a pedestal or four round legs, a seat, a
> foot ring and a low back. Part 3's cross foot, curved back rail and
> gas-lift sleeve, and its table work (bases, leaves, tilt-top, cabriole,
> turned legs by lathe), wait for phase 7. No piece lays the octagonal
> bricks yet. Question 30 (a basic brick or a procedural one where both
> fit) has a default in `special::round_for`: a post is a pole; a seat,
> foot or top is the fixed brick of exactly its size.

### Addendum, phase 7 (2026-11-18)

- The 1x1 round brick stands on a narrower foot and the 1x1 round plate
  carries a smaller disc on top, as the user showed in the game. Their
  proportions are LDraw's 3062b and 6141 (`special::FOOT`, `NARROW`,
  `BODY`, `LIP`); the plate is `Piece::RoundPlate`. LDraw's 2x2 round brick
  and plate are plain cylinders, so `B_2x2_Round` and `B_2x2F_Round` are
  `Piece::RoundWide`, drawn as a pole is.
- `B_2x2F_Octo` joins the octagonal plates.
- The square plate, round plate and thin lattice (`BP_SquarePlate`,
  `BP_RoundPlate`, `BP_LatticeThin`) are in the placer's catalogue, resized
  across both ways a stud at a time, never in thickness. The round plate is
  drawn as a disc, and the lattice as a thin plate until its pattern of
  bars is known.
- The palette offers one pole, resized along all three axes.

### 1.1 Research summary

#### What the game offers

Every brick the editor writes today is one of nine procedural microbrick
assets (`asset` in [brz.rs](../../editor/src/brz.rs)). A procedural brick
carries its size in the file; a *basic* brick has a size fixed by the
asset and carries none. The `brdb` crate, the community's reader and
writer of the save format that the editor already uses
([github.com/brickadia-community/brdb](https://github.com/brickadia-community/brdb),
CC0), lists the game's asset names in `assets::bricks` and the half-extents
of every basic brick in `assets::brick_sizes` (version 1.0.5, read from the
crate's source in the local cargo registry). Its comment says that list is
generated "from the in-game reflection dump", and that "basic-brick extents
are asset-defined and not carried in saves".

The game's own changelog for Alpha 5 Patch 5 says: "Added resizable Pole.
The resizer is currently unable to increase the radius properly", and that
"some of them are round, like poles and arches"
([Brickadia Alpha 5 Patch 5](https://brickadia.com/blog/brickadia-alpha-5-patch-5/)).
Nothing found in the public changelogs or in `brdb` names a hexagonal
brick.

A half-extent in the file is in game units, and the editor's own writer
records that "for a microbrick [it] is its size in cells" (`brick_for`).
So a half-extent of 5 is a brick 5 cells across: a 1x1 stud brick is 5 by
5 cells and 6 tall.

#### Candidate assets

The names below are placeholders until the user looks them up in the
game's asset folder. "Exists" means the name is in `brdb` 1.0.5; "shape"
is what the name and the sizes suggest and has not been seen.

| Placeholder | Candidate name | Kind | Size in cells (w × d × h) | Exists | Shape |
|---|---|---|---|---|---|
| `ASSET_POLE` | `PB_DefaultPole` | procedural | sized; which size components are radius and length is not known | high | medium: a cylinder, from the changelog's "resizable Pole" and "radius" |
| `ASSET_ROUND_PLATE` | `BP_RoundPlate` | procedural | sized; unknown | medium | low: a disc whose diameter can be set, if the name means what it says |
| `ASSET_ROUND_CAP` | `PB_RoundedCap` | procedural | unknown | medium | low |
| `ASSET_ROUND_1` | `B_1x1_Round` | basic | 5 × 5 × 6 | high | high: cylinder |
| `ASSET_ROUND_1F` | `B_1x1F_Round` | basic | 5 × 5 × 2 | high | high: disc |
| `ASSET_ROUND_2` | `B_2x2_Round` | basic | 10 × 10 × 6 | high | high: cylinder |
| `ASSET_ROUND_2F` | `B_2x2F_Round` | basic | 10 × 10 × 2 | high | high: disc |
| `ASSET_ROUND_4` | `B_4x4_Round` | basic | 20 × 20 × 6 | high | high: cylinder |
| `ASSET_OCTO_1F`, `ASSET_OCTO_2F` | `B_1x1F_Octo`, `B_2x2F_Octo` | basic | 5 × 5 × 2, 10 × 10 × 2 | high | medium: octagonal plates |
| `ASSET_OCTO_ROD_1`, `ASSET_OCTO_ROD_2` | `B_1x_Octo`, `B_2x_Octo` | basic | 5 × 5 × 5, 10 × 10 × 10 | high | medium: a length of octagonal rod; the `_90Deg` and `_T` assets beside them suggest elbows and tees of a rod system |
| `ASSET_CONE_1`, `ASSET_CONE_2` | `B_1x1_Cone`, `B_2x2_Cone` | basic | 5 × 5 × 6, 10 × 10 × 12 | high | medium: cone or frustum |
| `ASSET_HEX` | none found | unknown | unknown | none | none |

Two facts follow for furniture. The basic round bricks come in diameters of
5, 10 and 20 cells only, which at furniture scale are 20, 40 and 80 cm: a
bar stool's seat (10 cells) or a table's pedestal foot, never a chair's
leg (1 to 3 cells). So most round parts of furniture depend on the
resizable pole and plate, whose size rules are the first thing to look up.
And since no hexagonal brick was found, the bar stool's hexagon foot in the
brief may be an asset newer than `brdb` 1.0.5, or may be the octagonal
plate under another name; the design treats a hexagon as one more profile
and costs nothing if it does not exist.

### 1.2 Data model

#### The core type

A corner-mask brick stays exactly as it is: `CellBrick { mask, min, ext }`
in [shapes.rs](../../core/src/shapes.rs), 28 bytes, read by every fitter in
its inner loops. A round brick is a different thing: its solid is not the
hull of any corners, it is never chosen by a fitter, and nothing joins it
to a neighbour. Putting it into `CellBrick` (for instance by giving it a
mask value no shape uses) would make every fitter, `shape_info` caller and
mesh table check for it, and a wrong check would build a box where a
cylinder was meant. It goes in a list of its own instead:

```rust
// proposed: core/src/special.rs

/// The section of a brick that is not a corner mask, across its axis.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
#[repr(u8)]
pub enum Profile {
    /// a circle, or an ellipse in a box that is not square across
    Round,
    /// a regular octagon with its flats on the box's sides
    Octagon,
    /// a regular hexagon with two corners on the box's x (or first across) sides
    Hexagon,
    /// a round cone, its point at the narrow end
    Cone,
}

/// A brick laid by design where a part is known to be round: a box on the
/// lattice and the solid of `profile` pushed along `axis` through it.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Special {
    pub profile: Profile,
    /// 0, 1 or 2: the axis the section is pushed along
    pub axis: u8,
    /// for a cone, whether its point is at the high end of the axis
    pub flip: bool,
    pub min: [i32; 3],
    pub ext: [i32; 3],
}
```

It is plain data, `Copy`, 32 bytes, with no trait object. `Built` in
[spec.rs](../../core/src/spec.rs) and `furniture::Model` each gain
`specials: Vec<Special>` and `special_shades: Vec<u8>`, parallel to
`bricks` and `shades`. Forms that never lay one leave the lists empty and
pay nothing.

#### What the game can be given

```rust
// proposed: core/src/special.rs

/// How a brick of one asset may be sized.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Sizes {
    /// a basic brick: this size only, across, across, along
    Fixed([i32; 3]),
    /// a procedural brick: the least size, the step it grows by, and
    /// whether its two sizes across must be equal
    Free { least: [i32; 3], step: [i32; 3], most: [i32; 3], square: bool },
}

#[derive(Clone, Copy, Debug)]
pub struct Asset {
    /// the game's name; a placeholder until `confirmed`
    pub name: &'static str,
    pub profile: Profile,
    pub sizes: Sizes,
    /// whether the name, shape and size rules have been checked in the game
    pub confirmed: bool,
}

/// Every special brick the editor may write, in the order it prefers them.
pub const CATALOGUE: &[Asset] = &[/* the table of 1.1, `confirmed: false` */];

/// The asset that makes `s` exactly, if one does.
pub fn asset_for(s: &Special) -> Option<&'static Asset>;
```

The catalogue is in the core and not the editor because furniture code
asks it whether a part can be one brick before choosing how to lay it.

#### The setting

`Spec` gains `rounds: bool`, saved as `rounds = 1`, shown as a tick
**Round bricks** beside the sloped-pieces tick (`Spec::wedges`) and with
the same meaning: off, every special part is laid as microbricks. It is
off by default, and an asset with `confirmed: false` is never written
whatever the tick says. A save from before has no line and reads as off.

#### In the editor

| Place | Change |
|---|---|
| `state.rs` `Painted` | a second type `PaintedSpecial = (Special, Option<[u8; 3]>, usize, [i32; 3])` beside it |
| `tiles.rs` `Drawn` | `DrawnSpecial = (Special, [u8; 3])` beside it |
| `bricks.rs` `Bricks` | `shapes` keyed by a `u16`: 0 to 255 are masks as now, 256 and up a special look (`256 + profile * 6 + axis * 2 + flip`) |
| `mesh.rs` | `special_mesh(profile, axis, flip) -> ShapeMesh` |
| `brz.rs` | `special_for` beside `brick_for` |

### 1.3 Algorithm

#### Laying a special brick

Furniture lays a round part through one call:

```rust
// proposed: on `furniture::Lay`
fn special(&mut self, s: Special, shade: u8, rounds: bool);
```

If `rounds` is on and `asset_for(&s)` finds a confirmed asset, the brick
goes into `specials`. Otherwise its fallback goes into `bricks`: for
`Round` and `Cone`, the section fitted as an outline by `fit_planar` (a
disc, or for a cone a stack of shrinking discs joined by the chamfer of
`fit_stack::grow`, which is what `fit_lathe` does); for `Octagon`,
`parts::octagon`; for `Hexagon`, the hexagon's outline by `fit_planar`. The
fallback for one diameter is computed once and cached in a table keyed by
`(profile, diameter across, diameter across)`, since a chandelier lays the
same candle cup dozens of times.

A part whose size no asset makes exactly is laid as fallback. The
furniture code can round a size to one an asset makes where the design
allows it (a bar stool seat of 9 or 11 becomes 10 when a 10-cell disc
exists), through `Asset::nearest(want) -> Option<[i32; 3]>`; that choice
is the part's, not the catalogue's.

#### Sizes and orientations

A special brick's box is axis-aligned, so its orientation is one of three
axes (and for a cone, which end is the point). The orientation written to
the game is the one in `orient::ORIENT` whose `perm` sends the asset's
local length axis (assumed local z, to be confirmed) to the world axis
`axis`: 16 (Z+ unturned) for an upright pole, 3 (X+ 270, world = (z, x, y))
for one along x, 8 (Y+ 0, world = (y, z, x)) for one along y; a flipped cone
uses the direction opposite. Its size is the box's sizes permuted back by
the same `perm`, as `orient::Solver::place` does for microbricks. Its
position is `2 * min + ext - 1` in units, the formula `Solver::place`
already uses, so special and corner bricks share one lattice.

Which sizes a pole takes is the first open question. The design assumes
the least that the changelog implies: the length is free in whole cells,
and the diameter is free but may need to be equal both ways (`square:
true`). If the game's pole cannot be thinner than some diameter, every part
thinner than that stays microbricks.

#### Overlap with fitted bricks

A special brick owns its whole box. No corner-mask brick of the same piece
may have a cell inside that box, even where the round section leaves the
corners of the box empty. This costs nothing at run time (furniture lays
its parts in separate boxes already) and makes the check exact and cheap in
tests: every pair of a `Special` box and a `CellBrick` box is tested for
intersection. The alternative, letting microbricks fill the four corners
beside a pole, would let a round part be partly hidden and could not be
tested without sampling the cylinder.

`Model::distance` (used when furniture is joined to another form) gains the
exact distance to a capped cylinder, octagonal or hexagonal prism, or cone
for each special brick, through the same index of squares. When a join
cuts a form, each special brick inside the joined zone is first replaced by
its fallback microbricks, which the join then cuts as usual; a round brick
cannot be cut.

#### Turning, flipping and mirroring

`Special::turned(orientation)` maps the box as a `CellBrick`'s box is
mapped, and the axis by the orientation's `perm`; a turn that reverses the
axis toggles a cone's `flip`. Mirroring along the axis toggles `flip`;
across the axis it changes nothing, since every profile is symmetric
across its own axes. (A hexagon whose corners are on x stays so under a
mirror across x or y.)

#### The exporter

`brz.rs` gains:

```rust
// proposed
fn special_for(s: &Special, colour: Option<[u8; 3]>, place: [i32; 3], stuff: Stuff) -> Result<Brick, String>;
```

For a `Sizes::Free` asset it writes `BrickType::Procedural { asset, size }`
with the permuted size; for `Sizes::Fixed`, `BrickType::Basic(asset)`, which
carries no size. Colour, material, intensity and collision are chosen as
`brick_for` chooses them, from the same `Stuff`, so a brass pole is the
game's metal and a glass disc its glass. `furniture_stuff` looks bricks up
by `(mask, min, ext)`; it gains a second map keyed by `(profile, axis, min,
ext)` for special bricks. `prefab` writes the special bricks of each form
after its corner bricks, on the same grid.

#### The renderer

The vertex shader ([brick.vert](../../editor/src/shaders/brick.vert))
places a unit-box mesh at `brick_at + position * brick_size`. That works
unchanged for a special brick, because its box is axis-aligned; only its
mesh differs. `special_mesh` builds a unit box's prism of the profile along
the axis:

| Profile | Sides | Caps |
|---|---|---|
| Round | 32 flat facets (48 for any brick whose box is 40 or more across: the facets are then half a cell wide at most) | fans from the centre |
| Octagon | 8 facets | fans |
| Hexagon | 6 facets | fans |
| Cone | 32 triangles to the point | one fan |

The edge line is drawn where the per-vertex `rim` number nears 0, and each
triangle has its middle vertex at 1 and its rim edge opposite (see
`ShapeMesh` in [mesh.rs](../../editor/src/mesh.rs)). A side facet is a
quad cut from its middle into four triangles, as every face is now. The two
triangles on the caps' edges keep 0 on their outer edge, so the rim of
each cap is a line. The two triangles on the seams between facets carry 0
there for an octagon or hexagon, whose seams are real edges, and 1 at all
three vertices for a round brick, whose seams are not: a cylinder is drawn
with a line round each end and none down its side. The fragment shader
computes each pixel's normal from screen derivatives
([brick.frag](../../editor/src/shaders/brick.frag)), so a round brick is
shaded as facets. At 32 facets that shows on a large pole held close to the
camera; smooth shading would need a normal attribute and a second program,
which is left until the facets have been seen.

`Bricks::set_tile` takes the special bricks of a tile with the corner
bricks and sorts them into the same table, by look number instead of mask.
They are drawn in the same loop, one instanced call per look per tile, so
special bricks add at most 24 draw calls a tile and no shader.

#### Measurements and reports

A special brick fills a fixed share of its box:

| Profile | Share of the box |
|---|---|
| Round | $`\pi/4 \approx 0.785`$ |
| Octagon (regular, flats on the sides of a square) | $`2(\sqrt{2} - 1) \approx 0.828`$ |
| Hexagon (regular, corners on x, flats on y) | $`3/4`$ |
| Cone (to a point) | $`\pi/12 \approx 0.262`$ |

For example, a pole 2 cells across and 15 long fills
$`\frac{\pi}{4} \cdot 2 \cdot 2 \cdot 15 = 47.1`$ cells cubed, where a
square column of the same box would fill 60. `Model::volume` adds these. The furniture's error stays
0, because the game's brick is the shape the design asked for. The panel's
brick count says how many are special: "1,240 bricks (12 round)". A form
fitted by the general fitters never lays special bricks, so its error and
measurement are untouched.

#### Paste

Part 7 reads special bricks back: an asset found in `CATALOGUE` becomes a
`Special` whose axis is the world axis the asset's length is turned to and
whose box comes from its size (or, for a basic brick, from its fixed size
permuted by its orientation).

### 1.4 Existing modules to reuse

| Module | What is reused |
|---|---|
| [shapes.rs](../../core/src/shapes.rs) | `CellBrick` stays untouched; `ORIENT` for the special bricks' turns |
| [orient.rs](../../core/src/orient.rs) | the `perm` arithmetic of `Solver::place` for sizes and positions |
| [fit_planar.rs](../../core/src/fit_planar.rs) | `fit_planar`: the disc and hexagon fallbacks |
| [fit_stack.rs](../../core/src/fit_stack.rs), [fit_lathe.rs](../../core/src/fit_lathe.rs) | `grow`, `fit_lathe`: the cone fallback, and lathe-turned parts |
| [furniture/parts.rs](../../core/src/furniture/parts.rs) | `octagon`: the octagon fallback |
| [editor/src/mesh.rs](../../editor/src/mesh.rs) | `ShapeMesh` and its `rim` rule; the test `every_shape_is_closed_and_has_its_volume` as the model for the special meshes' test |
| [editor/src/bricks.rs](../../editor/src/bricks.rs) | `Bricks::set_tile` and the instanced draw |
| [editor/src/brz.rs](../../editor/src/brz.rs) | `brick_for`, `Stuff`, `furniture_stuff`, `lamp_light` |
| `brdb::assets::brick_sizes::brick_half_extent` | the fixed sizes of basic bricks, for the catalogue and for paste |

### 1.5 How detail scales with size

| Part's diameter across | What is laid |
|---|---|
| 1 | a column of microbricks; no round brick is thinner than this to be worth it |
| 2 to 4 | a pole if the game's pole goes this thin, else a square column (2) or an octagon (3, 4) |
| 5, 10, 20 (exact) | a basic round brick or plate where its height matches (6 or 2, or a stack of them), else the pole or plate |
| any other from 5 | the pole or round plate if confirmed, else the fitted disc |

### 1.6 Test plan

1. **Meshes.** For each profile and axis, `special_mesh` is closed and
   wound outwards, and its volume is the polygon's area times the length:
   for 32 facets, $`\frac{32}{2}\sin\frac{2\pi}{32} \cdot \frac{1}{4}`$ of
   the box within $`10^{-6}`$; a round brick has no rim edge down its side
   and an octagon has 8.
2. **Overlap.** For every furniture kind at its usual size and at three
   times it, with **Round bricks** on and every catalogue entry treated as
   confirmed, no `CellBrick` box intersects a `Special` box.
3. **Fallback is the same piece.** With the tick off, every piece's bricks
   cover the same cells within one cell of the round parts' boxes as with
   it on, and lie inside the piece's box.
4. **Export round trip.** A `Special` of each profile and axis written by
   `special_for` and read back by Part 7's reader gives the same
   `Special`; its orientation byte is the one `perm` predicts.
5. **Unconfirmed is never written.** With the catalogue as shipped
   (`confirmed: false`), a prefab of every kind contains only the nine
   microbrick assets.
6. **Volume.** `Model::volume` of a bar stool equals the sum of its
   corner bricks' volumes and its special bricks' shares, to $`10^{-9}`$.
7. **Turning.** A piece turned by each of the 24 orientations and turned
   back has the same special bricks.
8. **Timing.** Drawing a workspace of 2,000 bar stools (24,000 special
   bricks) adds no more than one draw call per look per tile, counted by
   `Bricks::calls`.

### 1.7 Open questions

1. The names and size rules of the pole, the round plate and any hexagonal
   brick: which size components are the radius and the length, the least
   diameter, whether the two diameters may differ, and the step.
2. Is a hexagonal brick in the game at all, or was the octagonal plate
   meant?
3. Should the exporter prefer one basic brick (fixed, cheap for the game)
   over a procedural one where both fit exactly, or always the procedural
   one for uniformity?

---

## Part 2. Replacing furniture styles

### 2.1 Research summary

[removals.md §2.3](removals.md#23-furniture-styles) lists 23 choices the
style makes today. They fall into three groups by what a player sees.

1. **Choices that change the piece's outline:** the leg, the chair back,
   the handle, what a cupboard or sofa stands on, a round or rectangular
   top, a cushion, rolled arms, the lamp shade, metal or wooden frame,
   candles or bulbs. A player choosing furniture for a room names these
   ("a round table with turned legs"), and Claude, driving the editor over
   MCP, needs to be able to ask for them by name to furnish a room to a
   description.
2. **Choices of one cell or of colour:** how heavy sections are (one cell
   either way), the top's overhang (0 or 1 cell), plank tops, an apron
   under a table, stretchers on chairs, the octagonal base of a
   candlestick. Each is visible but none is what a piece is asked for by.
3. **Choices tied to the style's identity alone:** Industrial's metal
   shade, Industrial's worktop colour, a picture frame's width by style.

The panel shows the kind's settings as drop-downs and ticks
(`style::settings`, drawn by `panel.rs` `furniture`). Every setting added
is a line a player reads past for every piece of that kind, so the second
group goes to the seed. The interface decision already made (the brief's
"Interface") puts "Random" at the top of every drop-down, which is the
natural home for "the seed picks".

The style also served one more purpose: one style and one seed made a
matching set, because `Set::of` is given no kind. A seed alone keeps that
property if `Set::of(seed)` draws its numbers in a fixed order whatever the
kind, which is what removals.md §2.3 notes; and `match_furniture` in
[state.rs](../../editor/src/state.rs) can copy explicit choices from one
piece to the others.

### 2.2 Data model

#### The choices

```rust
// proposed: core/src/furniture/settings.rs (style.rs renamed, as removals.md 3.3 suggests)

/// Every choice a piece's kind may offer, `None` for "Random": the seed picks.
/// One struct for all kinds, so that a table's legs can be copied to its
/// chairs; each kind shows only the fields its `settings` names.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub struct Look {
    pub base: Option<Base>,
    pub leg: Option<Leg>,
    pub foot: Option<Foot>,
    pub top: Option<Top>,
    pub leaves: Option<Leaves>,
    pub frame: Option<Frame>,
    pub back: Option<Back>,
    pub seat: Option<Seat>,
    pub arms: Option<Arms>,
    pub handle: Option<Handle>,
    pub stand: Option<Stand>,
    pub fronts: Option<Fronts>,
    pub shade: Option<Shade>,
    pub lamp_base: Option<LampBase>,
    pub lights: Option<Lights>,
    pub chandelier: Option<Chandelier>,   // Part 4
    pub bed: Option<BedDesign>,           // Part 5
    pub posts: Option<Posts>,             // Part 5
    pub tiffany: Option<TiffanyShade>,    // Part 6
    pub glass: Option<Glazing>,           // Part 6
}

pub enum Base { Legs, Pedestal, Trestle, Gateleg }                 // Part 3
pub enum Leg { Square, Tapered, Turned, Cabriole }                 // Trestle and Pedestal leave Leg for Base
pub enum Foot { Disc, Cross, Tripod, Platform }                    // a pedestal's foot, Part 3
pub enum Top { Rectangular, Round }
pub enum Leaves { None, Up, Down }
pub enum Frame { Wood, Metal }
pub enum Back { Slats, Ladder, Panel, Spindles, Balloon }          // Balloon is new: see 2.3
pub enum Seat { Bare, Cushion }
pub enum Arms { Square, Rolled }
pub enum Handle { Knob, Bar, None }
pub enum Stand { Plinth, Feet }
pub enum Fronts { Flat, Panelled }
pub enum Shade { Drum, Cone, Globe }
pub enum LampBase { Stem, Jar }
pub enum Lights { Candles, Bulbs }
```

Every enum derives `Clone, Copy, PartialEq, Eq, Debug` and has a `WORDS`
table of `(variant, word, label)`, so the save, MCP and the panel spell
each the same way and the panel's list is sorted from it.

`Furniture` loses `style`, `choice` and `second` and gains `look: Look`.
It keeps `count` (now also a chandelier's arms, a candlestick's candles and
a bed's pillows, which used `second`), `extra` (the kind's one tick) and
`shine`. The bookcase's `moulding` field is read by the storage kinds as
**Cornice and skirting**, which is the same thing it means on a bookcase.

`Set::of(style, seed)` becomes `Set::of(seed)` and `Set::for_piece(f)` fills
each `None` of `f.look` from it. `Set::of` draws its numbers in one fixed
order, one number per field, so adding a field at the end moves no earlier
choice, and two kinds with one seed get the same leg, back, handle and
frame.

#### What each kind shows

| Kind | Drop-downs (first entry Random) | Number | Tick |
|---|---|---|---|
| Cupboard | Handles, Stands on, Fronts | Doors | Cornice and skirting; A drawer under the doors |
| Chest of drawers | Handles, Stands on, Fronts | Drawers | Cornice and skirting; Two small drawers at the top |
| Sideboard | Handles, Stands on, Fronts | Doors | Cornice and skirting; Drawers in the middle |
| Kitchen cabinet | Handles, Fronts | Units | A drawer over each door |
| Dining table | Base, Legs, Top, Leaves, Frame | | Stretchers |
| Coffee table | Base, Legs, Top, Frame | | A shelf underneath |
| Side table | Base, Legs, Foot, Top, Leaves, Frame | | A drawer |
| Desk | Legs, Frame | Drawers | Drawers at both ends |
| Chair | Back, Legs, Seat, Frame | | Arms |
| Stool | Legs, Top, Seat, Frame | | |
| Bar stool | Base, Foot, Seat, Frame | | A back |
| Bench | Back, Legs, Seat, Frame | | A back |
| Armchair | Arms, Stands on | | |
| Sofa | Arms, Stands on | Seats | |
| Table lamp | Shade, Lamp base, Frame | | Lights shine in the game |
| Floor lamp, Pendant, Wall sconce | Shade | | Lights shine |
| Chandelier | Design, Lights (Brass only) | Arms | Lights shine |
| Candlestick | Frame | Candles | Lights shine |
| Tiffany lamp | Shade form, Glass | | Lights shine |
| Bed | Headboard (Back), Frame | Pillows | A footboard |
| Four-poster bed | Design, Posts | Pillows | Curtains |
| Painting, Portrait | as the paintings blueprint decides; this design keeps no frame setting | | A mount |

Foot appears only when Base is Pedestal; Legs only when Base is Legs or
Gateleg. The panel draws the row for a field only when the kind's
`settings` names it and its condition holds, which is a function
`Setting::shown(&Look) -> bool` beside each entry.

#### What goes to the seed, and what is fixed

| Choice | Becomes | Why |
|---|---|---|
| Weight of sections (`heavy`) | seed | one cell either way; no one asks for a piece by it |
| Top overhang | seed | 0 or 1 cell |
| Plank top | seed | a colour pattern on the top, which the colour sets also vary |
| Apron | seed, but always present under Turned, Tapered and Cabriole legs | an apron is what those legs are framed by in real tables (Part 3); a square leg may or may not have one |
| Stretchers on chairs, stools, benches | seed (a stool always has them, as now) | the Dining tick keeps its meaning |
| Panelled fronts | **Fronts** drop-down | a flat or panelled door is what a player sees first on a cupboard |
| Cornice and skirting on storage | the existing `moulding` field, as a tick | the bookcase already has this tick under this name |
| Shade colour metal (Industrial) | fixed: linen | the colour set can make it dark; the material stays cloth |
| Lamp base metal (Modern, Classical) | follows **Frame** | |
| Pottery jar on a table lamp | **Lamp base** | visible outline |
| Candlestick wood or metal | follows **Frame**; octagonal or square base by seed | |
| Slab top on a thin frame (Industrial) | follows **Frame** = Metal | it was always the metal frame's top |
| Worktop colour (Industrial) | fixed: the kitchen's worktop number `TOP` | |
| Upholstered headboard | **Headboard** gains Upholstered | |
| Picture frame width | fixed by size: `share(least, 0.08, 1, 4)`, with the moulded liner from 40 cells across | the user asked for the frame customisation to go |
| Colour palettes | one `"furniture"` list, the union of today's sets | as removals.md proposes |

#### How it is saved

The furniture line becomes 13 values, and the choices go on a line of
their own as words:

```text
furniture = chair,77,2,0,11,34,3,1,1,85,3,1,0
look = back:spindles,legs:turned,frame:metal
```

A field that is `None` is not written, so a piece left on Random has no
`look` line. Words and not numbers, because the line is also what Claude
sends over MCP (`mcp::changed` builds its text through `spec_text` and
`parse_spec`): `legs:turned` needs no table of what 3 means for which
kind. The MCP tool description lists each kind's words from the `WORDS`
tables, not by hand (the parallel-list problem of removals.md §6.2).

`parse_spec` reads three layouts of the furniture line:

| Values | From | Read as |
|---|---|---|
| 10 | a bookcase from before other kinds | as now |
| 16 | every save before phase 2 | the 11th value (style word) is read and not refused; `choice` and `second` are mapped to `look` and `count` by the old meaning of each kind's setting (table below); 0 means `None` |
| 13 | after phase 2 | as written |

The old meaning of `choice` and `second`, from today's `Set::for_piece` and
`settings`:

| Kind | `choice` 1, 2, ... | `second` 1, 2, ... |
|---|---|---|
| Dining, Coffee, Side | Legs: Square, Tapered, Turned; 4 is Base Trestle, 5 Base Pedestal | Top: Rectangular, Round |
| Desk | Legs: Square, Tapered, Turned | |
| Chair, Bench | Back: Slats, Ladder, Panel, Spindles | Seat: Bare, Cushion |
| Stool | Top: Rectangular, Round | Seat: Bare, Cushion |
| Armchair, Sofa | Arms: Square, Rolled | Stands on: Feet, Plinth |
| Storage kinds | Handles: Knob, Bar, None | Stands on: Plinth, Feet |
| Table lamp, Floor lamp, Pendant, Sconce | Shade: Drum, Cone, Globe | |
| Chandelier | | `count` = 2, 4, 8 |
| Candlestick | | `count` = 1, 3 |
| Bed | Headboard: Panel, Slats, Ladder | `count` = 1, 2 pillows |
| Painting, Portrait | handed to the paintings blueprint's field | |

**Where this differs from removals.md.** Rule 3 of
[removals.md §2.7](removals.md#27-old-save-files) reads the style word and
ignores it. That opens every old save, as required, but an old Classical
table whose `choice` was 0 had its legs from the style and will now have
them from the seed: the save opens as a different-looking table. A frozen
copy of today's `Set::of` arms for the five styles (about 40 lines in
`report.rs`, used by the reader only) can turn the style word and seed
into explicit `look` values for every field that is now a setting (leg,
back, handle, stand, fronts, frame, top, seat, arms, shade, lights). Old
saves then open looking as they did, except for the seed-only choices of
2.2 (weight, overhang, planks), which change by a cell. This blueprint
recommends the frozen copy; whether it is worth 40 lines kept for old
saves alone is open question 1.

### 2.3 Algorithm

1. `Furniture::of(kind)` sets `look` to all `None`.
2. `Set::of(seed)` draws one number per field in a fixed order and turns
   each into that field's value from a list per field. The lists are the
   union of what the five styles allowed, weighted as the styles were
   (for instance legs Square 3, Tapered 2, Turned 3, Cabriole 1), so the
   mix of pieces over many seeds is near today's.
3. `Set::for_piece(f)` replaces each drawn value by `f.look`'s where it is
   `Some`. A value the kind cannot build at its size falls back as now: a
   turned leg under 3 cells thick is square, a cabriole under 3 cells or
   12 tall is tapered.
4. `match_furniture` copies `seed`, `leg`, `frame`, `back`, `seat`,
   `handle` and `fronts` to the other pieces, and not `base`, `top`,
   `leaves` or any design: a set of chairs takes the table's legs, not its
   pedestal.

`Back::Balloon` is added because the Victorian mansion's dining chairs
want it: a balloon back is a rounded loop of a rail on two posts, with a
waisted join to the seat. It is drawn as an outline in the back's plane by
`fit_planar` (a superellipse of the back's width and height, its lower
third narrowed), one cell thick, and needs a back 7 cells wide; narrower,
it is a Panel.

### 2.4 Existing modules to reuse

| Module | What is reused |
|---|---|
| [furniture/style.rs](../../core/src/furniture/style.rs) | `Leg`, `Back`, `Handle`, `Stand`, `Shade`, `Field`, `Setting`, `settings`, `Set::for_piece`; renamed `settings.rs` |
| [furniture/parts.rs](../../core/src/furniture/parts.rs) | `leg`, `four_legs`, `back` keep their signatures |
| [report.rs](../../core/src/report.rs) | `spec_text`, `parse_spec`: the 13-value line and the `look` line |
| [editor/src/state.rs](../../editor/src/state.rs) | `usual_furniture` (keeps `look` across a change of kind where the field applies), `match_furniture` |
| [editor/src/panel.rs](../../editor/src/panel.rs) | `furniture`: the Style combo and "This seed's style" label go; one combo per `Setting` |
| [fit_planar.rs](../../core/src/fit_planar.rs) | the balloon back's outline |

### 2.5 How detail scales with size

The settings do not change with size. What a choice can show does, by the
thresholds already in the code: a tapered leg needs 2 cells, a turned leg
3 cells and 7 tall, a cabriole 3 cells and 12 tall, a balloon back 7 wide.
Below those the piece falls back to the next simpler leg or back, and the
panel says so in one line ("Too thin for turned legs: shown square").

### 2.6 Test plan

1. **Old saves open as they were.** For each kind and each style, a
   16-value line written by today's `spec_text` with a fixed seed reads
   to a `Furniture` whose `look` names the leg, back, handle, stand, top,
   seat, arms and shade that today's `Set::for_piece` gives (with the
   frozen copy), and the piece built from it has the same bricks where no
   seed-only choice differs.
2. **Explicit choices survive.** Every nonzero `choice` and `second` of
   the table above maps to the stated `look` or `count`.
3. **Round trip.** `spec_text` then `parse_spec` returns the same
   `Furniture` for 1,000 random `look` values over every kind.
4. **Sets match.** For 50 seeds, a dining table, a chair, a stool and a
   bench built with `Look::default()` share the same `Set` leg, frame,
   back and seat.
5. **Seeds differ.** Over 200 seeds every value of every field appears at
   least once, and no value has more than three times its weighted share.
6. **MCP refuses the removed.** A `style` word or the old 16-value line
   sent by a tool is refused with a message naming `look`
   (removals.md §2.7 rule 6).
7. **Panel.** For every kind, the panel draws exactly the rows of the
   table in 2.2 (by label), and a help entry exists for each.

### 2.7 Open questions

1. Keep a frozen copy of the five styles in the reader so that old saves
   look as they did, or read the style word and ignore it?
2. Should Coffee table and Armchair stay as kinds, given they are a side
   table and a sofa at other sizes?
3. Is **Frame** (wood or metal) wanted as a setting? It is the one place
   the Industrial look survives.

---

## Part 3. The bar stool and the tables

### 3.1 Research summary

#### Bar stools

"A typical bar stool seat is 30 in (76 cm)", against 18 in (46 cm) for a
dining chair, and many have "a foot rest to support the feet"; floor-mounted
ones "usually sit on a central column (pedestal)", others stand on legs, and
"most bar stools have no back"
([Wikipedia, Bar stool](https://en.wikipedia.org/wiki/Bar_stool)). At
furniture scale a chair's seat is 11 cells, so a bar stool's is
$`11 \cdot 76/46 \approx 18`$ cells, and its usual box is 10 by 10 by 19.
A round seat 40 cm across is 10 cells: exactly a `B_2x2F_Round` plate (10
across, 2 tall). The swivel shows from outside only as a collar under the
seat.

#### Tables

| Type | What defines it | Source |
|---|---|---|
| Pedestal | "a single, central foot" | [Wikipedia, Table (furniture)](https://en.wikipedia.org/wiki/Table_(furniture)) |
| Drop-leaf | "a fixed section in the middle and a hinged section (leaf) on either side that can be folded down"; the Pembroke is one | the same |
| Gateleg | "one or two hinged leaves supported by hinged legs" | the same |
| Refectory | "long tables designed to seat many people", an advance on the trestle table | the same |
| Loo table | a round or oval top that tilts, on a central pillar | the same |
| Tilt-top tea table | a round top on a "birdcage" that lets it tilt and turn, "a columnar pedestal and three cabriole legs ending in pad feet" | [Colonial Williamsburg, tilt-top tea table](https://emuseum.history.org/objects/98769/tilttop-tea-table); [Museum of the Home, pillar-and-claw tripod table](https://collections.museumofthehome.org.uk/object17873) |
| Victorian extending dining table | heavy turned legs, often "bulbous", on brass or porcelain castors, with a moulded edge to the top (dealer descriptions, 1840 to 1880) | [Antiques Atlas listing](https://www.antiques-atlas.com/antique/victorian_mahogany_extending_dining_table_a487/as328a487) |

#### Which are distinct at brick scale

A table at the usual size is 19 cells tall with legs 2 cells thick; a
dining table can be dragged to 60 or 80 cells long. Each type is judged by
what its outline shows at 19 tall and at about twice that.

| Type | In bricks | Decision |
|---|---|---|
| Four legs | today's | **Base: Legs** |
| Pedestal | one column and a foot; the foot is what differs: a disc, four splayed feet on the diagonals, a tripod, or a platform | **Base: Pedestal**, with **Foot** |
| Trestle | two end frames and a rail | **Base: Trestle** (today's) |
| Refectory | a long four-legged table with six or eight legs and floor stretchers; at brick scale that is Legs with more legs where it is long, which `tables::table` should do anyway | not a variant: a long table on Legs gains a middle pair of legs every 40 cells and box stretchers if Stretchers is ticked |
| Gateleg | eight turned legs (four fixed, two gates of two), an oval top; the gates show as extra legs under the leaves | **Base: Gateleg** |
| Drop-leaf | a narrow table with its leaves hanging straight down beside the legs: a distinct outline | **Leaves: Down** on any base; **Leaves: Up** shows them raised on brackets |
| Pembroke | a drop-leaf with short leaves and a drawer | the same as drop-leaf with a drawer at brick scale; dropped |
| Loo table | pedestal on a platform | **Foot: Platform** |
| Tilt-top tea table | pedestal on a tripod, top round; tipped, the top stands upright | **Foot: Tripod**; tipped up when the box is taller than it is deep by more than half the top (see 3.3) |
| Victorian turned legs and apron | the Turned leg grown with size: bulbs, rings, castors | the Turned leg's detail at larger sizes (3.5) |
| Cabriole | an S-curved leg: knee out, ankle in, pad foot | **Leg: Cabriole**, from 3 cells thick and 12 tall |

### 3.2 Data model

`Kind::BarStool` joins Seating, named `"barstool"` in saves, laid by a new
`seating::bar_stool`; usual size 10 × 10 × 19. Its settings are in the
table of 2.2: Base (Legs or Pedestal; Trestle and Gateleg are not offered),
Foot (Disc or Cross), Seat, Frame, and the tick **A back**.

The tables use `Look::base`, `leg`, `foot`, `top` and `leaves` from 2.2.
`Leaves` is shown on Dining and Side tables; Gateleg sets it to Up if it is
Random.

### 3.3 Algorithm

#### The bar stool

Box $`W \times D \times H`$; the seat's diameter $`S = \min(W, D)`$.

1. **Seat.** A round slab $`S`$ across and 2 thick at the top of the box
   (`Special` Round along z, or a 2x2F plate when $`S = 10`$), with a
   cushion 1 cell thick and $`S - 2`$ across on it if **Seat** is
   Cushion (the slab is lowered a cell to make room, as `seating::chair`
   does for a stool).
2. **Swivel collar.** A round slab $`\lceil S/4 \rceil + 1`$ across and 1
   tall under the seat, from $`H \ge 12`$.
3. **Pedestal.** A pole $`c = \max(1, \mathrm{round}(0.15 S))`$ across from
   the foot to the collar, centred (`parts::centred` keeps it on the
   middle). Foot: **Disc**, a round slab $`0.8 S`$ across and
   $`\max(1, H/12)`$ tall, or a hexagon of that size if the game has one;
   **Cross**, four feet along the diagonals, each a run of ramps from the
   column to the corners of the box (a 45 degree line is exact on the
   lattice in ramps, as the trellis's diamond laths are).
4. **Footring.** At $`0.4 H`$ above the floor, where a foot rests with the
   knee bent (a choice of this design). On a pedestal: a ring one cell
   thick, $`0.8 S`$ across, fitted as an annulus by `fit_planar` and laid
   as one layer, joined to the column by four spokes along x and y (two
   when $`S < 8`$). On legs: four rails one cell high between the legs, as
   a stool's are now.
5. **Legs.** For Base Legs: four legs under a round seat set in so their
   outer corners are inside the circle, as `seating::chair` sets them under
   an octagon; each leg is a pole when it is 2 or more across and the tick
   is on.
6. **Back.** If ticked: two posts carried up from the back legs (or one
   flat bar up from the collar on a pedestal) and a curved rail across,
   $`0.3 H`$ above the seat, drawn as an arc of the seat's circle one cell
   thick.

The brief's example (a pole, a round seat and a hexagon foot) is the
default: Base Pedestal, Foot Disc, laid as a hexagon where one exists.

#### Tables

The steps of today's `tables::table` stay, with these changes.

1. **Top.** Round tops are laid as a round slab (`Special` Round, or the
   round plate) where one fits; otherwise a disc fitted by `fit_planar` from
   12 cells across, and `parts::octagon` below that. (Furniture avoided
   fitting tops because "it is a fit to be run and measured for every top";
   a disc of one diameter is fitted once and cached, and a 12-cell octagon
   reads as an octagon.) A top 2 or more thick gets a thumbnail edge: its
   lower outer edge is a ring of ramps (`parts::ring` with `up = 1`) one
   cell wide.
2. **Legs.** As now, with **Cabriole**: the leg is a stack of sheared
   blocks along its height, offset outward at the knee (the top third) by
   up to a third of its thickness and inward at the ankle, each offset a
   ramp, as a leaning book is sheared (`leaning` in
   [furniture.rs](../../core/src/furniture.rs)); a pad foot one cell wider
   than the ankle at the floor.
3. **Pedestal.** A column in the middle: a pole (with the tick) or a
   turned column from `fit_lathe` on a baluster profile (a vase at the
   bottom third, a ring, a straight shaft, a collar) from 4 cells across,
   and a square column below. Foot:
   - **Disc:** a round slab $`0.55`$ of the top across.
   - **Cross:** four splayed feet on the diagonals, each a run of ramps
     falling from the column's foot to the floor at the corners, with a
     toe block (a claw from 8 cells long: three one-cell knuckles on the
     toe).
   - **Tripod:** three feet at 0°, 120° and 240° about the column, each a
     curved leg (the cabriole's profile laid along its direction), fitted
     cell by cell by `fit_volume` from a stroke along the leg's curve
     (`sdf::Stroke`) when the foot reaches 12 cells or more; below that,
     Cross. A 120° line is not on the lattice, so a thin tripod leg is a
     staircase, and Cross is the closer small version.
   - **Platform:** a triangular or square plinth one fifth of the top
     across, with three or four bun feet (round slabs) under its corners.
4. **Tilt-top.** A Side table on Foot Tripod whose box is taller than its
   depth by more than half the top's diameter is built tipped up: the top
   stands upright on the high-y side of the column, as such tables stood
   against a wall, and the box's height is the top's diameter. This needs
   no setting: the player makes the box tall and narrow.
5. **Leaves.** Down: the top is cut to its middle third across y, and a
   leaf one cell thick hangs straight down from each long edge, as deep as
   a third of the height. Up: the top is whole, and under each outer third
   a bracket (Legs) or a gate (Gateleg) holds it.
6. **Gateleg.** Four fixed legs at the corners of the middle third; two
   gates, each two legs joined by top and bottom rails, swung out under the
   leaves; low stretchers joining all fixed legs. All legs are Turned
   unless Legs says otherwise. The top is oval (Round on a long box).
7. **Long tables.** A table on Legs longer than 40 cells has a middle pair
   of legs every 40 cells, as a long bench does now.
8. **Victorian turned legs.** The Turned leg from 4 cells thick is a lathe
   profile (`fit_lathe`): from the floor, a castor (a round slab 1 cell
   tall, from 6 cells thick), a bun, a long bulb whose widest part is the
   leg's full thickness, a ring, a collar, and the square block the apron
   meets. From 8 cells thick the bulb is reeded (Part 5's reeding).
9. **Apron.** Under Turned, Tapered and Cabriole legs always; under
   Square legs as the seed says. From 16 cells of top, the apron's lower
   edge has a bead: a ring of ramps one cell wide.

### 3.4 Existing modules to reuse

| Module | What is reused |
|---|---|
| [furniture/tables.rs](../../core/src/furniture/tables.rs) | `table`, `desk`; the trestle as is |
| [furniture/seating.rs](../../core/src/furniture/seating.rs) | `chair`'s stool path and its rails; the inset of legs under a round seat |
| [furniture/parts.rs](../../core/src/furniture/parts.rs) | `octagon`, `ring`, `leg`, `four_legs`, `centred`, `share` |
| [furniture.rs](../../core/src/furniture.rs) | `leaning` (shearing by ramps) for the cabriole; `Lay::piece` |
| [fit_planar.rs](../../core/src/fit_planar.rs) | discs and the footring's annulus |
| [fit_lathe.rs](../../core/src/fit_lathe.rs) | turned columns and Victorian legs |
| [fit_volume.rs](../../core/src/fit_volume.rs), [sdf.rs](../../core/src/sdf.rs) | the tripod's curved feet (`fit_volume`, `Stroke`) |
| Part 1 | `Lay::special` for poles, round seats and tops |

### 3.5 How detail scales with size

| Size | Bar stool ($`S`$ across, $`H`$ tall) | Table (leg thickness $`s`$, top's least side $`L`$) |
|---|---|---|
| smallest | $`S < 5`$ or $`H < 6`$: a column and a square seat | $`L < 5`$: today's block; $`s = 1`$: square legs |
| small | $`S`$ 5 to 7: octagon seat, column, two spokes to a square footring | $`s = 2`$: tapered; pedestal column square; Cross foot |
| usual | $`S`$ 8 to 11: round seat (a 10-cell plate when exact), collar, four spokes, round footring | $`s = 3`$: turned (blocks), cabriole; octagon top under 12 |
| large | $`S`$ 12 to 19: cushion with a welt (a one-cell ring a shade darker at its edge); foot with a bevelled rim | $`s`$ 4 to 5: lathe-turned legs; fitted round top from 12; thumbnail edge from top thickness 2; tripod feet from 12 cells reach |
| very large | $`S \ge 20`$: footring on a bracket per spoke; a gas-lift sleeve on the column (a slab 2 cells wider over its upper third) | $`s \ge 6`$: castors; $`s \ge 8`$: reeded bulbs; claws on Cross feet from 8 cells; apron bead from 16 |

### 3.6 Test plan

1. **Bar stool proportions.** At 10 × 10 × 19 the seat's top is at 19,
   the footring at $`8 \pm 1`$, the column centred on the box within half a
   cell, and every brick lies in the box.
2. **Variants differ.** At 10 × 10 × 19, Pedestal and Legs differ in at
   least 25% of the cells below the seat; Disc and Cross feet differ in at
   least 40% of the lowest 2 layers.
3. **Bases differ.** For a dining table 44 × 24 × 19 and at twice that,
   every pair of Legs, Pedestal, Trestle and Gateleg differs in at least
   20% of the cells under the top.
4. **Leaves.** Down: no brick of the top lies over the outer thirds, and
   two leaves hang down to $`2H/3 \pm 1`$. Up: the top covers the box.
5. **Symmetry.** Every table and bar stool with symmetric settings is its
   own mirror image across x and across y, brick for brick, except the
   Tripod foot (mirror image across y only).
6. **Supported.** Every brick of every piece touches the floor or a brick
   below it or beside it (no part hangs in the air), as the existing
   furniture tests check.
7. **Tilt-top.** A side table 16 × 8 × 24 on a tripod has its top's
   bricks in a slab at most 3 cells deep in y.
8. **Thresholds.** Turned legs at $`s = 3`$ are blocks and at $`s = 4`$ a
   lathe fit; a cabriole at $`s = 2`$ is built as Tapered.
9. **Determinism and seeds.** One seed builds the same bricks on one
   thread and on all; two seeds with Random settings give different pieces
   in at least 20 of 50 tries.
10. **Timing.** A dining table 80 × 40 × 40 with lathe-turned legs builds
    in under 50 ms in release; a bar stool in under 5 ms.

### 3.7 Open questions

1. Is a separate **Bar stool** kind wanted, or a **Base** setting on the
   Stool kind (with the user dragging it tall)?
2. Should the tilt-top be a tick instead of following from the box's
   shape?
3. Are castors wanted on Victorian legs at all? At 4 cm a cell they appear
   only on legs 6 cells (24 cm) thick, which is a very large table.

---

## Part 4. Grand chandeliers

> **Done on 2026-11-18** (phase 8, stream C, branch `furniture8`). The
> user removed the plain Brass design and asked that the lights and the
> detail grow with the size. What was built differs from this design as
> follows.
>
> - Four designs: Georgian, Maria Theresa, Basket and Gasolier, the
>   **Design** drop-down (`choice`) with Random first. The smallest of
>   them is today's small chandelier; under 10 cells across or 8 tall it
>   is the pendant of `lights`. **Arms** (`count`) is the lowest tier's
>   arms, or a basket's candles, 0 for the size's. There is no **Lights**
>   (Candles or Bulbs) setting: it was Brass's. The usual size is
>   32 × 32 × 36.
> - Every part is drawn as cells and joined into boxes by colour
>   ([cells.rs](../../core/src/furniture/cells.rs)), not by `fit_lathe`,
>   `fit_volume` or `sdf::Stroke`: a stroke is a cube of the arm's
>   thickness at each point of the Bézier, stepped so that each cube meets
>   the next face to face. The quarter turns are of cells about the middle
>   of the plan's largest square, so the four-fold symmetry is exact. Arms
>   are odd in thickness in a square of odd side and even in an even one,
>   so that an arm along an axis lies on it.
> - Angles are turned by a polynomial (`cells::cos_sin`), for the reason
>   step 9 gives for the parabola.
> - Lights: `MOST_LIGHTS` is 24 per piece, up from 8. A chandelier carries
>   8 under 20 cells of radius, 16 under 40 and 24 from 40, spread over its
>   flames at $`\lfloor k n / m \rfloor`$; the rest glow. The game
>   publishes no light limit of its own, only a per-player quota of
>   components that each server sets; 24 is one light to each arm of the
>   largest lowest tier, and under the dressed pine's 40.
> - Drops, beads, festoons and the other glass of a chandelier are the
>   game's glass and do not stop a player (question 2, decided here: a
>   chandelier hangs at head height, and one-cell strings would snag). The
>   frame of metal is solid.
> - Upper tiers stand a fifth of the height above the tier below, not a
>   quarter: at a quarter, three tiers and the canopy need a chandelier
>   half as tall again as it is wide.
> - Not built: the bead ring on the rose, the Georgian spire arms and
>   waterfall, the Maria Theresa crown of glass leaves and inner bag, the
>   basket's waterfall, the gasolier's acanthus collar (all from 40 cells
>   of radius), and Maria Theresa bands as flat bands two cells wide
>   (they are one cell).

### 4.1 Research summary

The parts of a chandelier have names that this design uses as they are
defined in [Wikipedia's article](https://en.wikipedia.org/wiki/Chandelier)
and its glossary: the **arm** ("the light-bearing part ... also sometimes
known as a branch"), the **arm plate** ("the metal or wooden block placed on
the stem, into which the arms slot"), the **baluster** ("a turned wood or
molded stem forming the axis", alternating narrow and bulbous parts), the
**bobèche** ("a dish fitted just below the candle nozzle, designed to catch
drips of wax"), the **candle cup or nozzle**, the **canopy** ("an inverted
shallow dish at the top", from which festoons hang), the **festoon** ("glass
drops or beads draped and hung across or down"), the **finial** at the
bottom of the stem, the **tent** (necklaces of drops from the canopy), the
**bag** ("strings hanging from a circular frame and looped back into the
centre underneath"), and the **waterfall** (concentric rings of icicle
drops). A **drop** is a small glass piece drilled at one end, a **prism** "a
straight, many-sided drop", and **pendeloques** pear-shaped drops.

The designs that differ:

| Design | What defines it | Source |
|---|---|---|
| Dutch brass | "a large sphere on a central stem and curved arms" swooping low | Wikipedia, Chandelier |
| Georgian (English glass, 18th century) | glass baluster stem; early ones "molded and uncut, often with solid rope-twist arms", later cut; arms in tiers | Wikipedia, Chandelier |
| Regency tent and bag, and French Empire | a tent of drops from a canopy to a hoop and a bag or waterfall under it; after the 1811 Glass Excise Act "broken glass cut into icicles" | Wikipedia, Chandelier |
| Maria Theresa | "no central baluster", and "curved flat metal arms" between moulded glass sections | Wikipedia, Chandelier |
| Victorian gasolier | branched fixtures for gas with hollow arms to the burners, glass shades added against glare | Wikipedia, Chandelier |

#### Which are distinct at brick scale

| Design | In bricks | Decision |
|---|---|---|
| Brass | stem, a ball (a sphere by `fit_round`) under the arm plate, low S-arms, no glass | **Brass**: today's chandelier is its small size |
| Georgian | a stem of glass vases and balls, arms in 1 to 3 tiers, bobèches with drops, festoons from the canopy | **Georgian** |
| Regency tent and bag; Empire basket | a cone of bead strings above a hoop, a bulb of strings below, candles on the hoop: no arms, no stem | **Basket** (one design: the Regency and Empire forms differ in ornament on the hoop, not in outline) |
| Maria Theresa | a frame of flat bands, crown ring above and arm ring below, arms rising outward from the lower ring, every band strung with beads; a hollow centre | **Maria Theresa** |
| Gasolier | brass tube arms 2 cells thick, gas cocks, upturned glass shades round a bulb, no drops | **Gasolier** |
| "Crystal chandelier" | glass drops on any frame | not a design: it is what Georgian, Maria Theresa and Basket are made of |

Georgian and Maria Theresa are the closest pair. Both have S-arms and
glass; the Georgian is a vertical stem with arms branching from it, and the
Maria Theresa a wide basket-shaped frame round empty space. The test in 4.6
measures that difference (cells of the middle fifth of the width that are
filled) and the pair is kept only if it holds at the usual size.

### 4.2 Data model

```rust
// proposed, in settings.rs
pub enum Chandelier { Brass, Georgian, MariaTheresa, Basket, Gasolier }
```

`Kind::Chandelier` keeps its name and shows **Design** (Random first),
**Arms** (`count`: arms in the lowest tier, 0 for as many as the size has
room for), **Lights** (Candles or Bulbs, Brass only; old Modern and
Industrial saves were bulbs) and the shine tick. Its usual size grows to
32 × 32 × 36 (about 1.3 m across at furniture scale). A new colour number
`GLASS = 8` is added to the furniture's numbers, written as the game's
glass by `furniture_stuff` through architecture.md's `Stuff::Glass` and
`GLASS_INTENSITY`.

The number of tiers comes from the size (4.5); a separate setting would be
one more row for a choice the box's height already makes.

### 4.3 Algorithm

The chandelier hangs from the top of its box. Write $`R = \min(W, D)/2`$
and $`H`$ for the height. Parts are laid from the ceiling down.

1. **Ceiling rose.** A lathe-turned disc ($`\max(2, 0.2R)`$ in radius, 1 or
   2 tall) at the top; from $`R \ge 24`$ a bead ring round it (glass cells
   every other cell of its circle).
2. **Suspension.** From the rose to the canopy: a rod (1 cell) for
   $`R < 20`$, and a chain from 20: links 3 cells long, each a one-cell
   loop in a vertical plane, turned a quarter between neighbours (the
   alternate link is the same loop along y). A loop of 3 by 1 by 4 is
   laid as four bricks, so a chain of 20 links is 80 bricks.
3. **Canopy.** An inverted dish (lathe profile) at the top of the body.
4. **Stem.** Brass and Gasolier: a lathe profile of rings and vases in
   metal. Georgian: a glass baluster of alternating vases and balls, each
   a lathe part, with the arm plate at three fifths of the way down.
   Maria Theresa and Basket: none.
5. **Arms.** An arm is a curve in the vertical plane through the axis. In
   (distance from the axis, height) it is a cubic Bézier from the arm
   plate $`(r_0, z_0)`$ through $`(r_0 + 0.6\ell, z_0 - 0.5\ell)`$ and
   $`(r_1, z_0 - 0.5\ell)`$ to the nozzle $`(r_1, z_1)`$, with
   $`\ell = r_1 - r_0`$ and $`z_1 = z_0 + 0.15\ell`$: it leaves the plate
   downward, swings out and rises to the candle, which is the S of a
   Georgian arm. It is flattened by `curves::flatten` over
   `curves::rational_bezier` with all weights 1. The arm is laid in one of
   two ways:
   - along x (0 degrees), it lies in a plane of cells; a 1-cell arm is the
     curve's cells, and a thicker one the curve stroked (`sdf::Stroke`)
     and fitted by `fit_volume` in its own box;
   - along a diagonal (45 degrees), the stroke is fitted the same way in
     its box.
   Each is fitted once and copied by quarter turns about the axis (the
   bricks turned by `shapes::transform_mask` and their boxes rotated), so
   arms are exactly alike and the chandelier has four-fold symmetry.
   Counts are 4 (axes) or 8 (axes and diagonals) below 16 arms; from 16 a
   tier has $`N`$ arms at $`360/N`$ degrees, each fitted by `fit_volume`,
   which steps but at arm thickness 2 or more reads as a curve.
   Maria Theresa's arms are flat bands (2 cells wide, 1 thick) rising
   from the lower ring outward and up in the same S, laid as a band of a
   distance measure.
6. **Tiers.** Lower tier at $`r_1 = 0.9R`$, upper tiers each at
   $`0.6`$ of the radius below and $`0.25H`$ higher, turned half an arm
   from the tier below (as the rug's medallion layers are turned half a
   lobe), so the upper candles show between the lower.
7. **Nozzle, bobèche, candle, flame.** At each arm's end: a bobèche (a
   round slab $`\max(3, 0.12R)`$ across, a 1x1F round plate where that is
   5), a nozzle cup (1 cell taller), a candle (`LINEN`, 1 or 2 cells across,
   $`\max(2, 0.08H)`$ tall) and a flame (`LIGHT`, 1 cell) through
   `Room::lamp`. Gasolier: a glass shade in place of the candle, a tulip
   (a lathe profile widening upward) round a `LIGHT` bulb, glass
   (`GLASS`) frosted by its colour.
8. **Drops.** From each bobèche's rim, a drop at each axis point:
   pendeloques (a 1-cell chain link and a 1 by 1 by 2 glass body) from
   $`R \ge 12`$; prisms (1 by 1 by 3 glass) alternating with them from
   $`R \ge 20`$.
9. **Festoons.** Strings of beads (glass cells, one every other cell) from
   the canopy's rim to each lower arm's nozzle, and from nozzle to nozzle,
   sagging as a parabola $`z(x) = z_0 - s\,(1 - (2x/L)^2)`$ with sag
   $`s = 0.15L`$. A parabola and not a catenary, because the catenary's
   `cosh` does not give the same last bit on every machine, which is the
   reason `pictures.rs` draws hills with straight lines. Over a span this
   short the two differ by under a cell.
10. **Basket.** No arms. A hoop (a one-cell ring at $`0.55H`$ below the
    top, radius $`0.9R`$) with $`N`$ candles standing on it; a tent of $`2N`$
    bead strings from the canopy's rim to the hoop (each a straight line of
    beads in its radial plane); a bag of $`2N`$ strings from the hoop
    curving in to a point $`0.35H`$ below it, along
    $`r(z) = 0.9R\,(1 - t^2)`$ for $`t`$ from 0 at the hoop to 1 at the
    point; a pendeloque at the point.
11. **Maria Theresa.** A crown ring at the top, a lower ring at
    $`0.6H`$ below it, eight vertical bands between them bowed outward,
    arms from the lower ring, every band and arm strung with beads on its
    outer edge, and a short bag under the lower ring.
12. **Finial.** A glass or brass drop at the bottom of the stem (lathe).
13. **Lights.** Every flame or bulb is a `LIGHT` brick that glows. At most
    `MOST_LIGHTS` (8) carry a point light; today the first eight laid do
    (`lamps.truncate`). They are chosen evenly instead: of $`n`$ flames,
    those at indices $`\lfloor k n / 8 \rfloor`$ for $`k = 0..7`$, so the
    light is spread round the chandelier and not bunched in one tier.

How lit bricks are written today: `Room::lamp` records the brick's index
in `Model::lamps`, its colour number `LIGHT` becomes `Stuff::Lamp` or
`Stuff::Glow` in `furniture_stuff`, written with material `GLOW`,
intensity 10, and, for a lamp that shines, the `Component_PointLight` of
`lamp_light`. Nothing about that changes; glass drops are the one new
material.

### 4.4 Existing modules to reuse

| Module | What is reused |
|---|---|
| [furniture/lights.rs](../../core/src/furniture/lights.rs) | `chandelier` as the Brass design's small size; `pendant` as the smallest fallback; `shade` for the gasolier's globes |
| [fit_lathe.rs](../../core/src/fit_lathe.rs) | rose, canopy, stem parts, bobèches, gas shades, finial |
| [fit_round.rs](../../core/src/fit_round.rs) | `fit_round`: the Brass design's ball |
| [curves.rs](../../core/src/curves.rs) | `rational_bezier`, `flatten`: the S-arms |
| [sdf.rs](../../core/src/sdf.rs), [fit_volume.rs](../../core/src/fit_volume.rs) | `Stroke`, `fit_volume`: arms thicker than a cell and arms off the axes |
| [shapes.rs](../../core/src/shapes.rs) | `transform_mask`, `quarter`: copying an arm by quarter turns |
| [pattern.rs](../../core/src/pattern.rs) | `Numbers` for the seed's choices; the rug's half-turn of layers as the rule for tiers |
| [editor/src/brz.rs](../../editor/src/brz.rs) | `furniture_stuff`, `lamp_light`, and `Stuff::Glass` from architecture.md |

### 4.5 How detail scales with size

| $`R`$ (cells) | All designs | Georgian | Maria Theresa | Basket | Gasolier |
|---|---|---|---|---|---|
| under 5, or $`H < 8`$ | today's pendant | | | | |
| 5 to 9 | one tier of 4 arms, 1 cell thick; rod; flames | glass stem as blocks | two rings, 4 bands | 8 strings each way | 4 arms, globes 3 across |
| 10 to 19 | 8 arms; bobèches; lathe stem from 3 cells across | drops from 12; festoons from 14 | beads on bands | 16 strings | 6 arms, tulips; gas cocks from 14 |
| 20 to 39 | two tiers where $`H \ge 1.2R`$; chain; prisms | 8 + 8 arms; canopy festoons | inner bag; 12 arms | 24 strings; drops on the hoop | 8 arms in two tiers |
| 40 and over | three tiers; 16 to 24 arms; bead ring on the rose | upper tier of short spire arms; waterfall of prisms | crown of upturned glass leaves | 48 strings; a waterfall under the bag | acanthus collar on the stem (lathe with 8 lobes, `fit_volume`) |

### 4.6 Test plan

1. **Symmetry.** Every design with 4 or 8 arms per tier is its own image
   under a quarter turn about the axis, brick for brick.
2. **Counts.** Flames equal arms times tiers (Basket: candles on the
   hoop) at $`R`$ = 8, 16, 32, 48; point lights are $`\min(8, n)`$ and
   evenly spread (no two within $`n/16`$ indices of each other).
3. **Distinct designs.** At 32 × 32 × 36, the filled share of the middle
   fifth of the width (the stem's column) is above 30% for Georgian and
   Brass and below 10% for Maria Theresa and Basket; every pair of designs
   differs in at least 25% of filled cells.
4. **Glass.** Every brick numbered `GLASS` is written with material
   `GLASS`; no flame is glass; every bead touches another bead or a part.
5. **Hanging.** Every brick is connected to the rose through touching
   bricks (a flood over face and edge neighbours from the rose reaches all
   of them).
6. **Growth.** The brick count rises at each step of $`R`$ = 8, 16, 32, 64
   for each design.
7. **Bounds and determinism.** No brick outside the box; one seed builds
   the same bricks on one thread and on all.
8. **Timing.** A Georgian chandelier 96 × 96 × 100 builds in under 500 ms
   in release.

### 4.7 Open questions

1. Is the cap of 8 point lights per piece right for a 24-candle
   chandelier, or should a large chandelier carry fewer, stronger lights
   placed at the tiers' centres?
2. Should drops and beads let a player walk through them (as grass blades
   do), since a chandelier hangs at head height?
3. Is the Brass design wanted beside the four grand ones, or should
   today's chandelier be only the small fallback?

---

## Part 5. Four-poster beds

> **Done on 2026-11-18** (phase 8, stream C, branch `furniture8`). The
> user asked for curtains as a tick and the Elizabethan among several
> designs. Question 3 was not answered, and the plan's choice stands: a
> kind of its own (`fourposter`, in Beds), because a design on Bed would
> change the plain bed's usual height and settings. What differs:
>
> - Settings: **Design** (`choice`: Elizabethan, Full tester, Half tester,
>   Canopy), **Posts** (`second`: Turned, Reeded, Plain) and **Curtains**
>   (`extra`, on). There is no Pillows setting; the plain bed inside sets
>   its pillows by its width.
> - Everything but the plain bed is drawn as cells, kept out of the bed's
>   box. Posts are stacked rounds of their profile, not `fit_lathe`; reeds
>   are cut from 8 cells across. Plain posts are square, without chamfers.
> - Curtains are pleated as columns set back a cell in turn (the plan's
>   variant without sloped pieces), always. The valance hangs at the box's
>   edge, under the tester, since the posts stand at the edge.
> - The coffers and the headboard's panels are counted from the nearer
>   side, so that every design is its own mirror image across x.
> - Not built: chamfers, gadroons, the double valance, the fringe, carved
>   figures, the half tester's brackets, and curtains drawn closed
>   (question 1 is still open).
>
> **Changed on 2026-11-19** (branch `furniture9`), at the user's request
> that an extended bed have more pillows and "multiple repeating curtains
> sections rather than just stretching". The curtains are panels about 12
> cells wide (`four_poster::panels`: as many as leave each nearest 12, so
> 8 to 17 wide from a side of 12), each gathered by its own tie to a
> quarter of its width and flaring to four fifths at the floor, pleated
> from its own edges. The valance's swags are a panel long, and always
> scalloped (they were one to 24 cells, and a plain band under 24). The
> pillows are as many as fit at 12 cells and a gap of one
> (`bed::pillows`), the room shared among them: two at the usual size,
> three at one and a half times as wide, four at twice.

### 5.1 Research summary

A four-poster has posts at each corner from the floor to a tester, a
canopy over the bed. The canopy and curtains "keep the bed warmer and
screen it from light and sight", and finials are "decorative end caps for
the bed posts"
([Wikipedia, Canopy bed](https://en.wikipedia.org/wiki/Canopy_bed)). The
hangings are an outer valance round the top ("the crowning element in a
set of bed hangings", usually three pieces), side curtains covering "the
upper half of the bed", wider foot curtains, a headcloth "as wide as the
bed" below the tester at the head, and bases covering the lower frame
([Wikipedia, Bed hangings](https://en.wikipedia.org/wiki/Bed_hangings)).

| Period | What defines it | Source |
|---|---|---|
| Elizabethan | massive oak, a carved panelled headboard rising to a wooden tester, foot posts free-standing with large carved bulbs; the Great Bed of Ware (c. 1590) is 267 cm high, 326 wide, 338 deep, "oak, carved and originally painted, with marquetry panels" | [Wikipedia, Great Bed of Ware](https://en.wikipedia.org/wiki/Great_Bed_of_Ware); the cup-and-cover bulb as an Elizabethan turned ornament: [Early Oak Reproductions](https://www.earlyoakreproductions.co.uk/detail-quality/carved-cup-and-cover-oak-four-poster-bed-option-5349.php) (a maker's description) |
| Georgian and Federal | slender mahogany posts, "baluster-and-urn-turned", the foot posts with "reeded baluster shafts above fluted urns" and the head posts plain (they were hidden by hangings) | [Mount Vernon, high-post bedstead](https://emuseum.mountvernon.org/objects/1969/highpost-bedstead) |
| Victorian full tester | "detailed front posts on a vase-turned section resting on block supports" | Britannica, tester (quoted in search results; the page refused automated reading): [britannica.com/technology/tester](https://www.britannica.com/technology/tester) |
| Victorian half tester | a canopy over the head half only, carried by the headboard, with no foot posts | the same |
| Canopy (rods and drapery) | light frames of "metal rod ... or carved wood", most traditional ones with "a Victorian aesthetic" | Wikipedia, Canopy bed |

#### Which are distinct at brick scale

The bed at furniture scale is 1.5 m wide (36 cells) and a four-poster 2.2 m
tall (55 cells). A post is about a twelfth of the width: 3 cells.

| Design | In bricks | Decision |
|---|---|---|
| Elizabethan | a solid wooden tester with a cornice, coffered underneath; a full-height panelled headboard; foot posts with a bulb twice the shaft's width | **Elizabethan** |
| Georgian | four slender posts, a light frame with a fabric valance | **Full tester**, Posts: Reeded |
| Victorian full tester | the same outline with heavier vase-turned posts on square blocks; at posts of 3 cells the two differ by a ring or two | **Full tester**, Posts: Turned (one design with two post profiles) |
| Victorian half tester | head canopy only, curtains from it, foot posts absent | **Half tester** |
| Canopy | 1-cell rods, fabric swagged over the top rails, no cornice | **Canopy** |
| Lit à la polonaise (crown on bent posts) | distinct, but no planned build needs it | dropped |

### 5.2 Data model

```rust
// proposed, in settings.rs
pub enum BedDesign { Elizabethan, FullTester, HalfTester, Canopy }
pub enum Posts { Turned, Reeded, Plain }
```

`Kind::FourPoster`, `"fourposter"` in saves, in the Beds group as
"Four-poster bed"; usual size 36 × 54 × 56; laid by a new
`bed::four_poster` that calls `bed::bed` for the frame, mattress, pillows
and blanket inside its posts. Settings: Design, Posts, Pillows (`count`),
and the tick **Curtains** (`extra`, on by default). A new colour number
for drapery is not needed: hangings are `FABRIC` and their lining
`ACCENT`.

### 5.3 Algorithm

Box $`W \times D \times H`$, head at high y. Post thickness
$`s = \mathrm{clamp}(\mathrm{round}(W/12), 1, 8)`$; Elizabethan foot posts
twice that at the bulb.

1. **Bed.** `bed::bed` lays the frame, mattress, pillows and blanket in the
   box between the posts, to the height a plain bed has.
2. **Posts.** Four posts (two for Half tester, at the head) from the floor
   to the tester's underside. Each post's profile, from the floor:
   - **Turned:** a square block to the top of the bed rail (the "block
     support"), a vase, a ring, a long shaft tapering slightly, a collar.
     From $`s \ge 4`$ it is a lathe profile by `fit_lathe`; at $`s = 3`$,
     blocks of two widths as `parts::leg` turns a leg.
   - **Reeded:** the block, an urn (lathe), then a shaft with $`n`$ reeds:
     the shaft's circle less $`n`$ shallow grooves, one cell wide and one
     deep, fitted by `fit_volume` as architecture.md's fluted shafts are
     (Part 1, step 4), with $`n = 4\lfloor \pi s / 8 \rfloor`$, from
     $`s \ge 8`$; below 8 the shaft is plain round.
   - **Plain:** a square post, chamfered on its four upright edges by
     ramps from $`s \ge 3`$.
   - **Elizabethan foot posts:** the block, then a cup-and-cover bulb (a
     lathe profile: a cup, a waist, a domed cover) $`2s`$ across over a
     fifth of the post's height, then a column (Turned shaft).
   Head posts of Full tester and Canopy are plain (the hangings hid them).
3. **Finials.** On top of each post where nothing covers it (Canopy, Half
   tester's head posts above the canopy): an urn or ball (lathe; a round
   brick where one fits) of $`s + 2`$ across.
4. **Tester.**
   - **Elizabethan:** a wooden slab covering the whole bed at the top of
     the box, $`\max(2, H/20)`$ thick, with a cornice round it (the
     bookcase's `moulding` chamfer, on four sides) and a frieze below (a
     band one cell proud), and its underside coffered: a grid of sunk
     panels, each one cell recessed, cells 6 to 10 across by size.
   - **Full tester:** a frame of four rails one cell square along the posts'
     tops, and the valance below it.
   - **Half tester:** a frame over the head third of the bed, carried by the
     head posts and two brackets (ramps) from the headboard.
   - **Canopy:** four rails one cell across and two arched rails crossing
     the top (`curves::arch`, a segmental arch of rise $`W/6`$), no
     cornice.
5. **Valance.** A fabric band round the tester's frame, $`H/10`$ deep, one
   cell thick, standing a cell outside the posts. Its lower edge is
   straight for Elizabethan and Full tester under 24 cells of bay, and
   from 24 is scalloped: each bay cut into swags whose lower edge is the
   parabola of 4.3 step 9, with a tassel (one `ACCENT` cell and one below
   it) at each swag's join. Canopy: the fabric hangs over the top rails
   and sags between them in the same parabola.
6. **Curtains.** If ticked: at each post, a curtain gathered back (tied
   to the post at $`0.45H`$), and a headcloth across the head between the
   head posts from the tester to the headboard. A curtain is a sheet of
   pleats. In plan it is a triangle wave one cell deep and 4 cells per
   pleat, laid as upright ramps: each pleat is two ramps whose sloped
   faces meet at a crease, one facing out and one in, the full height of
   the curtain in one brick each (so a curtain 40 cells tall and 12 wide
   is 6 bricks, and its pleats read in light and shade). Above the tie, the
   curtain's width is a quarter of the bay; below it, it flares to half
   the bay at the floor, laid as two slabs of pleats with a step at the tie
   (a tie-back band of `ACCENT`, 1 cell). A curtain narrower than 6 cells
   is a flat sheet; with sloped pieces off, pleats are alternate columns
   set back a cell.
7. **Headboard.** Elizabethan: full height to the tester, panelled in a
   grid of sunk panels whose upper row is arcaded (each panel's top a round
   arch, `curves::arch`, as an outline in the panel's plane, one cell
   proud), with marquetry as two colours of panel from 32 cells wide.
   Full tester and Half tester: a panelled headboard to $`0.45H`$, with a
   shaped crest (a segmental arch outline) from 24 wide; Half tester's
   rises to the canopy. Canopy: the plain bed's headboard (Part 2's Back).
8. **Footboard.** Low (the plain bed's) for Full tester and Canopy; none
   for Elizabethan (the foot posts stand free); Half tester's plain bed
   footboard.

#### How folds read in bricks

A fold is a change of facing. On the lattice the cheapest faithful fold is
a crease between two upright ramps, which the game draws with a line along
the crease and two shades of the one colour either side. Curved folds
fitted cell by cell would step at every layer, which reads as stacked
plates, not hanging cloth. So drapery is drawn only with creases running
the way gravity hangs it (upright), and swags only along their lower
edge, where a curve one cell thick is a line and not a surface.

### 5.4 Existing modules to reuse

| Module | What is reused |
|---|---|
| [furniture/bed.rs](../../core/src/furniture/bed.rs) | `bed` for the frame, mattress and bedding inside the posts |
| [furniture/parts.rs](../../core/src/furniture/parts.rs) | `leg` (turned blocks for thin posts), `back` (the plain headboard), `ring` |
| [furniture.rs](../../core/src/furniture.rs) | `moulding` (the Elizabethan cornice), `Lay::piece` (pleats and chamfers) |
| [fit_lathe.rs](../../core/src/fit_lathe.rs) | turned posts, urns, cup-and-cover bulbs, finials (as architecture.md uses it for pillars) |
| [fit_volume.rs](../../core/src/fit_volume.rs) | reeded shafts, by the method of architecture.md Part 1 step 4 |
| [curves.rs](../../core/src/curves.rs) | `arch`: arcaded panels, crest, the canopy's arched rails |
| Part 4 | the parabola of swags |

The pillar module itself (`core/src/pillar.rs` of architecture.md) is not
called: a bed post is not one of the orders, and what the two share is
`fit_lathe` with a profile and the fluting method, which both call
directly.

### 5.5 How detail scales with size

| Bed width $`W`$ | Posts ($`s`$) | Tester and hangings | Headboard |
|---|---|---|---|
| under 12 or $`H < 20`$ | today's bed with four square posts to the top | a slab or four rails | plain |
| 12 to 23 ($`s`$ 1 to 2) | square posts; Elizabethan bulbs as a block 2 wider | rails; straight valance; flat curtains | Back setting |
| 24 to 35 ($`s = 3`$) | turned blocks; chamfered Plain posts | pleated curtains; Elizabethan cornice | panelled; crest |
| 36 to 59 ($`s`$ 3 to 4) | lathe-turned from 4; cup-and-cover bulbs | scalloped valance from 24 per bay; tassels; coffers | arcaded panels |
| 60 to 95 ($`s`$ 5 to 7) | urns with gadroons (8 lobes, `fit_volume`) | double valance (outer and inner) | marquetry from 32 |
| 96 and over ($`s = 8`$) | reeded shafts | swags in two layers; fringe (alternate cells along the hem) | carved figures as relief silhouettes (a picture's rule drawn one cell deep) |

### 5.6 Test plan

1. **Posts.** Elizabethan has two free foot posts and none at the head
   corners outside the headboard; Half tester has no brick in the foot half
   above the mattress's height except bedding and footboard.
2. **Distinct designs.** At 36 × 54 × 56, every pair of designs differs
   in at least 20% of the cells above the mattress.
3. **Post profiles.** At $`s = 8`$, Reeded shafts have $`n`$ grooves
   counted round the shaft at mid height; at $`s = 4`$, Turned and Reeded
   differ only in the urn and shaft.
4. **Pleats.** A curtain 12 wide and 40 tall is at most 8 bricks above
   the tie; its plan is a triangle wave of period 4.
5. **Symmetry.** Every design is its own mirror image across x.
6. **Supported.** Every brick of the tester and hangings is connected to a
   post through touching bricks.
7. **Bedding inside.** The mattress and pillows lie inside the posts and
   no hanging intersects them.
8. **Determinism and timing.** One seed builds the same bricks on any
   number of threads; a bed 96 × 140 × 150 builds in under 1 s in release.

### 5.7 Open questions

1. Should curtains be drawn closed (a sheet across each side) as a
   choice, or always tied back?
2. Is the Elizabethan design wanted in a Victorian mansion? Elizabethan
   revival beds were made in the period, so it fits a Gothic Revival
   house.
3. Should the four-poster be a design setting on the existing Bed kind
   (one kind, two usual heights) instead of a kind of its own?

---

## Part 6. The stained-glass (Tiffany) lamp

> **Done on 2026-11-18** (phase 8, stream C, branch `furniture8`). The
> user asked for the stained-glass colours and transparent glass by the
> colour's alpha. What differs:
>
> - Colour numbers: 0 bronze and 1 foil (both written as the game's
>   metal), 5 the bulb (`LIGHT`, so that `Room::lamp` makes it a light as
>   it does every lamp's), and the eight glasses at 2, 3, 4 and 6 to 10.
>   The glass carries an alpha of 128, which the exporter writes as the
>   game's glass at intensity 5, in place of `Stuff::Glass`.
> - Four sets of colours: Jewel (ruby, cobalt, emerald and amber, the
>   stained glass's set in glass.md), then one for each glazing. A lamp
>   starts in its glazing's set.
> - The shell is drawn as cells: those of the solid of revolution with a
>   cell outside it beside, above, or at a corner of either (not below, so
>   the shade is open underneath). Each cell's piece is worked out from
>   its angle and its arc down the section, and the foil goes on the side
>   of the higher-numbered piece. No lathe bricks are cut.
> - Racemes are spaced evenly round the rim and moved a little by the
>   seed, not packed as the rug's circles.
> - Not built: wing veins and graded colour within a piece (from 64
>   across). Whether the bulb lights the room through the glass in the
>   game is untested (question 1).
>
> **Pass 1 of the user's review, 2026-11-19** (branch `furniture9`). The
> user found it "all brown", stepped and not see-through, and asked for
> smoothness, transparency, and poles and round microbricks. Measured at
> 14 across before: glass in 4 cells of 9 against foil in 5 (pieces of
> 3), dark amber and olive glass, an alpha of 128 drawn half solid, and
> a line of foil beside every edge of bronze as well as the bronze. Now:
>
> - The shade's outer cells are each the sloped piece nearest the corners
>   of the cell that lie in the solid of revolution (`tiffany::smooth`, a
>   table of the 256 corner sets: the piece of exactly those corners, or
>   one corner off), and the cells just outside it that hold five corners
>   or more are added, so the outline follows the curve. Runs of the same
>   piece along x or y are joined (`Cells::shaped`). The furniture's
>   distance now takes every hull piece (`hull_planes`), not just ramps
>   and hips.
> - Pieces are two fifths of the shade across, 5 to 9 cells (were an
>   eighth, 3 to 6); a piece's width round the shade is measured at its
>   layer's radius, so a cell a step in falls in the same piece; no foil
>   beside the bronze; the wisteria's flowers are pieces 3 cells tall
>   across the raceme (were 2, two to a row). At the usual size the glass
>   is 1.6 to 2.1 times the foil; a large wisteria, with hundreds of small
>   flowers, about even.
> - Bright sets of many hues, a piece in four a tone on and one in twelve
>   the bright jewel; glass at alpha 102 (the game's 6, the editor's 105 of
>   255).
> - The rim a bronze band with the rounded microbrick at each corner of
>   its plan; the foot round slabs (`Room::disc`: the game's round brick
>   where one is the size, a short pole otherwise); the stem poles between
>   round collars; a pole finial a twelfth of the shade tall from 12
>   across.
> - Pass 2, grids at other angles for the shade, waits for multi-grid
>   builds.

### 6.1 Research summary

Tiffany Studios' leaded lamps use "the copper-foil technique" in place of
lead came: each piece of glass is wrapped in "thin strips of copper foil"
and the pieces are soldered together on a wooden mould; the bases were
bronze, made by the studio
([Wikipedia, Tiffany lamp](https://en.wikipedia.org/wiki/Tiffany_lamp)).
Egon Neustadt's classification of the shades, given there, includes "the
flowered cone and globe lamps" and lamps "with irregular lower borders and
irregular upper and lower borders", whose crown suggests branches;
geometric shades use "triangles, squares, rectangles, and ovals". Clara
Driscoll is credited as the designer of the most valued shades, including
the Wisteria, about 1905
([Cleveland Museum of Art, Pony Wisteria](https://www.clevelandart.org/art/2018.261)).

Sizes: the large Wisteria lamp is 27 in high with an 18 in shade (68.6 ×
45.7 cm) ([Crystal Bridges Museum](https://crystalbridges.org/artworks/2021-16)),
and its shade is "around 2,000 pieces of glass"
([Virginia Museum of Fine Arts](https://vmfa.museum/wp-subsite/?p=366964)).
Dragonfly lamps are leaded glass and bronze, about 1900 to 1910, one of
them 27 in tall ([Dayton Art Institute](https://www.daytonartinstitute.org/do-see/collection-highlights/dragonfly-lamp-clara-driscoll);
[Brooklyn Museum](https://brooklynmuseum.org/objects/1308)).

At furniture scale the Wisteria is 17 cells tall with a shade 11 cells
across. Its shade's surface is about 200 square cells, so at the smallest
readable piece (2 cells across, 4 square cells) it holds about 50 pieces
against the real 2,000. A shade has to be about 60 cells across before
pieces are as many as a few hundred. The lamp is therefore simple at its
usual size and shows its designs only when made large, which is what the
brief asks.

#### Which are distinct at brick scale

| Form or glazing | In bricks | Decision |
|---|---|---|
| Cone | straight sloped sides: long ramps round the lathe rings | **Cone** |
| Dome (globe) | a curved shell | **Dome** |
| Irregular lower border | a dome whose lower edge droops in lobes, with an openwork crown | **Irregular** |
| Geometric glazing | rows of rectangles, colour graded by row | **Geometric** |
| Dragonfly | a band of dragonflies round the lower part over a geometric ground | **Dragonfly** |
| Wisteria | hanging clusters of small pieces in lavender and blue over leaves | **Wisteria** |
| Other flowered (peony, tulip, poppy) | a band of round flowers; at brick scale close to a coarser Wisteria with different colours | dropped |

### 6.2 Data model

```rust
// proposed, in settings.rs
pub enum TiffanyShade { Cone, Dome, Irregular }
pub enum Glazing { Geometric, Dragonfly, Wisteria }
```

`Kind::Tiffany`, `"tiffany"` in saves, in Lights as "Tiffany lamp"; usual
size 14 × 14 × 20. Settings: **Shade form**, **Glass**, shine. Like a
picture, its colour numbers are its own (`Furniture::pictured` gains it):

| Number | Part | In the game |
|---|---|---|
| 0 | bronze base | metal |
| 1 | foil and solder lines | metal, dark bronze |
| 2 | bulb | glow, with a point light |
| 3 to 10 | glass colours 1 to 8 | glass, `GLASS_INTENSITY` |

This reuses architecture.md's glass: `Stuff::Glass` and `GLASS_INTENSITY`.
It differs from the window in one place: the window's lead came is "plastic,
solid, dark grey", and here the lines are the game's metal. Tiffany's foil
and solder were patinated to a bronze colour that reads as metal beside
the base, where medieval lead is dull grey. `paint.rs` gains colour sets
"Dragonfly" (amber, olive, deep blue, green, with dark wing glass),
"Wisteria" (lavenders, blues, leaf greens, sky) and "Geometric" (amber,
cream, green, red bands).

### 6.3 Algorithm

Box $`W \times D \times H`$. Shade diameter $`S = \min(W, D)`$, shade height
$`0.45 S`$ for Cone and Dome, $`0.55 S`$ for Irregular.

1. **Section.** The shade is a hollow lathe profile in (distance from the
   axis, height): Cone, a straight line from the crown radius $`0.12S`$ to
   the rim $`S/2`$; Dome, a quarter ellipse from crown to rim with a short
   upright skirt at the rim; Irregular, the Dome's. The wall is one cell
   thick, two from $`S \ge 48`$ (the glass layer and a line layer
   behind it, see step 6).
2. **Fit.** `fit_lathe` builds the shell as rings of ramps and corner
   pieces, as it builds a vase's hollow.
3. **The cartoon.** The design is drawn on the shade unrolled: a point of
   the shell has coordinates $`(u, v)`$, $`u`$ the arc length round the
   axis at its own radius and $`v`$ the arc length down the section from
   the crown, both in cells. The angle round the axis is computed by a
   polynomial arctangent written with additions, multiplications and
   divisions only, for the reason `pictures.rs` gives for avoiding `sin`:
   so the same seed is the same lamp on every machine. A rule (as the
   rug's) gives each $`(u, v)`$ a region number and a colour number.
4. **Glazings.**
   - **Geometric:** rows of rectangles round the shade, each row as tall
     as the rectangles are wide (2 to 6 cells by size), staggered by half a
     piece as bricks in a wall (the `Masonry` layout of
     [pattern.rs](../../core/src/pattern.rs) on the unrolled strip, its
     mortar becoming foil lines); colours graded from dark at the crown to
     light at the rim, with a band of a contrasting colour two rows above
     the rim.
   - **Dragonfly:** the Geometric ground, and round the lower third a band
     of $`n = \lfloor \pi S / 18 \rfloor`$ dragonflies (at least 3), heads
     down towards the rim, bodies along $`v`$. Each dragonfly is a body
     (a line of dark glass 1 cell wide, 2 from 32), two eyes (single cells
     of a bright glass, the jewels), and four wings (two pairs, each a
     pointed lobe drawn as the rug draws a pointed lobe: what two discs
     have in common). From $`S \ge 64`$ the wings carry veins (foil lines
     inside them, the filigree).
   - **Wisteria:** a sky ground at the crown, leaves (pointed lobes in
     greens) in the upper half, and racemes: each a column of small round
     pieces hanging down, tapering to a point, in three lavender or blue
     tones by height, placed by the rug's circle packing on the strip so
     they do not overlap; their tips set the lower edge for Irregular.
5. **Lines.** Every border between two regions is a foil line one cell
   wide on the inner side of the region's edge, the rule of the window's
   lead and the rug's outline. A region narrower than 2 cells is joined to
   its neighbour. The rim and the crown edge are foil.
6. **Cutting the lathe bricks.** The shell's bricks from step 2 are long
   rings of ramps and boxes. Each brick is walked along its long axis, cell
   by cell, and cut where the region at the cell's middle (mapped to
   $`(u, v)`$) changes, so each piece is one colour. A ramp cut along its
   length is still a ramp (the reason `Lay::piece` cuts mouldings only
   along their length), so the shell's surface is unchanged and only the
   number of bricks grows. Lines along $`v`$ (between rows) fall between
   rings and need no cut. With a two-cell wall, the inner layer is all
   foil colour, which seen from inside is the lead pattern's shadow.
7. **Irregular border.** For Irregular, cells of the skirt below the
   lowest raceme tip at their $`u`$ are removed, so the rim follows the
   flowers; the crown above $`v = 0.15`$ of the section is openwork: bronze
   branches (strokes of 1 cell) with gaps between them.
8. **Crown.** A bronze cap (lathe) over the hole, with a vent ring and a
   finial.
9. **Bulbs.** One bulb (`LIGHT`, 2 cells) under the crown for
   $`S < 24`$; three on a cluster from 24, each with a point light (three
   of the piece's eight).
10. **Base.** Bronze: a domed foot (lathe), a stem, and arms up to the
    shade's rim or a socket under the crown. The seed picks a stick base
    (slender stem, ribbed from 20 cells tall) or, for Wisteria, a tree-trunk
    base: a stem fitted by `fit_volume` with four or five root lobes at the
    foot, each a stroke along a curve out to the foot's edge.

### 6.4 Existing modules to reuse

| Module | What is reused |
|---|---|
| [fit_lathe.rs](../../core/src/fit_lathe.rs) | the shade's shell, the crown, the base |
| [pattern.rs](../../core/src/pattern.rs) | `Masonry` (the geometric rows), the rug's pointed lobes and circle packing (`rug_garden` and its helpers), `Numbers`, `joined` for the flat parts |
| [furniture/pictures.rs](../../core/src/furniture/pictures.rs) | the rule of exact arithmetic for shapes; `pictured` colour numbering |
| [furniture/lights.rs](../../core/src/furniture/lights.rs) | `Room::lamp` for the bulbs |
| [fit_volume.rs](../../core/src/fit_volume.rs), [sdf.rs](../../core/src/sdf.rs) | the tree-trunk base and the openwork crown's branches |
| architecture.md Part 4 | `Stuff::Glass`, `GLASS_INTENSITY`, the one-cell lead rule |

### 6.5 How detail scales with size

| $`S`$ | All glazings |
|---|---|
| under 8 | today's table lamp with a Cone or Globe shade in one glass colour; no lines |
| 8 to 15 | shell; Geometric rows of 3-cell pieces whatever the glazing (Dragonfly and Wisteria need more room) |
| 16 to 31 | Dragonfly: bodies and wings as single pieces; Wisteria: racemes of 3 to 5 pieces; Irregular lower edge |
| 32 to 63 | eyes as jewels; two-cell bodies; racemes in three tones; openwork crown; three bulbs |
| 64 and over | wing veins; graded colour within a region (each piece's colour chosen from two neighbouring set colours by its $`v`$); two-cell wall |

### 6.6 Test plan

1. **Glass is glass.** Every brick numbered 3 to 10 is written as `GLASS`;
   lines and base are metal; bulbs glow.
2. **No bare joins.** No glass cell touches a glass cell of another colour
   across a face.
3. **Lines are one cell.** No 2 by 2 square of the unrolled strip is all
   line, except where three regions meet.
4. **Pieces.** Every piece is at least 2 cells across.
5. **Shell is the lathe's.** The cut shell covers exactly the cells the
   uncut `fit_lathe` shell covers, brick for brick by volume (to
   $`10^{-9}`$), for each form at $`S`$ = 16, 32, 64.
6. **Growth.** Pieces increase at each of $`S`$ = 16, 32, 64, 128 for
   every glazing.
7. **Distinct.** Cone and Dome at $`S = 32`$ differ in at least 15% of
   shell cells; the three glazings differ in at least 30% of glass cells'
   colours.
8. **Symmetry.** A Geometric shade with $`k`$ pieces a row is its own
   image under a turn of $`360/k`$ degrees, to within the cells a turn
   off the lattice cannot match; on 4 or 8 it is exact.
9. **Determinism and timing.** The same bricks on any number of threads;
   a lamp with $`S = 128`$ in under 400 ms in release.

### 6.7 Open questions

1. Does a point light inside a closed glass shade light the room in the
   game, or does glass stop it? If it stops it, a second light under the
   rim is needed.
2. Should the Tiffany shade be a shade choice on the existing table lamp,
   floor lamp and pendant (Tiffany made all three) instead of a kind?

---

## Part 7. Prefab paste and the missing-brick registry

> **Done on 2026-11-18** (phase 7, branch `placer`), with the brick placer
> the user asked for the same day. What was built differs from this design
> in these ways.
>
> - A pasted prefab is a Bricks form (`Form::Bricks`), not `Form::Pasted`:
>   the form the placer places single bricks in, so that a paste is edited
>   brick by brick (question 4, settled by the placer). Its bricks are kept
>   in the save and on the clipboard as one line of text
>   (`brickloft_core::bricks::text`), not as a file in the imports folder.
> - Bricks a unit off the grid are not dropped: each of the up to eight
>   parities is a Bricks form of its own, a unit off the first, so that
>   every brick keeps its place.
> - Glass comes in as a colour with alpha (`glass::alpha_for`), which goes
>   out as the same glass; metal, glow, translucent and hologram keep their
>   material and intensity; what a brick stops and whether it is seen are
>   kept.
> - Box-shaped basic bricks (a brick or plate with studs on its side or one
>   stud on top) are drawn as boxes of their size and written back as their
>   own assets (question 2). The game's own brick and studded cube are not
>   offered or drawn, at the user's choice: they are listed as missing.
> - The list of missing names is `missing-bricks.txt` in the folder of
>   this computer's settings (`places::device()`; question 1), in the
>   format of 7.2. It is shown in the palette as the names left out of the
>   last paste (question 3).
> - Bricks on grids of their own are counted and not read. A prefab of the
>   editor's own still pastes as its forms.
>
> Each of the user's prefabs in `New Examples` and `New Bricks` pastes and
> copies back with every drawable brick the same in asset, size, turn,
> place, colour, material and intensity (the example `bricks_picture paste`
> checks it).

> **Changed on 2026-11-18** (branch `placefix`), after the user tried the
> placer in the editor.
>
> - The palette is a bar across the top of the view, there whatever form
>   is edited, with the colour of the next brick at its start. Bricks is no
>   longer in the Form list (`Menu::OFFERED`). `Form::Bricks` stays as the
>   form that holds placed bricks, saves them and is pasted into: the first
>   brick dropped on a grid makes one, a click on one of its bricks edits
>   it, and MCP's `add_form` with `form = bricks` still starts one. While
>   one is edited the panel shows "Placed bricks" in place of the Form
>   list, and the Bricks section, with **Bricks move** in it, in place of
>   the size, texture and colour settings.
> - No dropped brick was ever placed. The drop of a saved form is looked
>   for first, and it took egui's drag-and-drop payload without looking at
>   its type: `DragAndDrop::take_payload` empties the one slot before it
>   downcasts, so the palette's brick was thrown away. Both drops now take
>   only a payload of their own type. The earlier tests called
>   `State::drop_brick` directly and so never met it; the test
>   `a_brick_dragged_from_the_bar_onto_the_view_is_placed_and_drawn`
>   drives egui with pointer events at screen scales 1, 1.5 and 2, through
>   the pixel and ray of the view (`palette::view_ray`), to the brick built
>   and handed to the view.
> - A resize along one axis after another put the first back. The pull of
>   a side kept the brick as it was when a pull of that brick first began,
>   and the pull of another side went on from it. A pull now belongs to
>   one side of one brick as it was last left (`state::bricks::Pull`).
> - Found on the way: the form being edited, when built behind the window,
>   was not drawn again when its bricks came if their number had not
>   changed, so a brick moved in a large paste stayed where it was on
>   screen. `DrawnFrom` now holds the form its bricks were built from.
> - A brick carried from the palette over the view is drawn where it would
>   land, lit and in its colour inside a pale glass, or as red glass where
>   there is no room, and is placed exactly as shown (`state::bricks::Landing`,
>   worked out before any form is switched to or made; `palette::carry`).
>   Its icon follows the pointer only over the panel and the bar. Escape,
>   or letting go off the view, puts it back.
> - The Move and Resize modes and their keys M and R are gone. A brick
>   picked alone always has its side dots; the arrows stand at the picked
>   bricks and slide them along an axis, stopping short of a brick; a drag
>   of a picked brick moves the picked bricks, and with Ctrl held keeps
>   them on the level through the point held. With several picked there
>   are no dots.

> **Changed on 2026-11-18** (branch `placer2`), at the user's request: "a
> mini search bar", "a horizontal scroll bar", and bricks that "snap to
> positional units" so that they can be centred.
>
> - The brick bar has a search box after the colour button. It keeps the
>   bricks every typed word of which is in the palette's name or the game
>   asset name, in any case (`palette::matches`); Escape in it empties it.
> - The icons are one row in a `ScrollArea::horizontal` with its scroll
>   bar always shown, solid under the icons, and the wheel over it scrolls
>   it sideways. The search box stays outside the scrolling part. The bar
>   is the same height at any window width and with any number of icons.
> - A placed brick's low corner is held in units, half cells
>   (`Brick::low`), and its size stays in cells. Placing, the arrows and
>   the drag move it a unit at a time; resizing keeps the asset's steps.
>   Overlap is tested in units, and touching bricks may stand. A dropped
>   brick's middle goes to the unit nearest the pointer, or within a
>   microbrick of it to the middle that centres it on the brick it lands
>   on or sets it flush with one of that brick's sides
>   (`state::bricks::across`; [algorithm.md](../algorithm.md#where-a-dropped-brick-lands)).
> - Drawn, picked, outlined and given dots at its true place: a brick a
>   unit off its form's cells is built on the cell below (`Brick::cell`)
>   and drawn that unit further (`Brick::odd`). A form moved up to a
>   Bricks form stops against its bricks taken in lots by parity, and a
>   Bricks form is left out of the union of joined forms.
> - The save's text holds the low corner in units; the save version stays
>   3, since it was not yet released. A .brz is written with each brick's
>   exact middle.
> - A pasted prefab is one Bricks form, whatever its bricks' parities. The
>   user's examples before and after, in forms: Circular Window 3 to 1,
>   Creeping Vine 2 to 1, Smaller Flowers 3 to 1, Smaller Pond Reeds 1 to
>   1, Smaller Sunflowers 8 to 1, Styled Bench 5 to 1, Windowed 3 to 1,
>   and the three clipboards of `New Bricks` 2, 1 and none (one brick the
>   editor does not draw) to 1, 1 and none. Every drawable brick of each
>   still comes back the same in every respect.
> - MCP's `place_brick` and `move_bricks` take microbricks that may end
>   in a half, as every length MCP takes, and `list_bricks` gives them so.

### 7.1 Research summary

Today `brz::read` refuses any file that names an asset outside the nine
microbricks, and any microbrick file without Brickloft's forms in its
description ([brz.rs](../../editor/src/brz.rs)). `brdb` reads every brick
of a file: its asset (basic or procedural, with size), position,
direction and rotation, colour, material and intensity, collision flags
and components. Basic bricks carry no size; `brdb` gives their half-extents
by name (`assets::brick_sizes::brick_half_extent`). A file's bricks are on
grids: grid 1 is the world's, and others are entities such as a frozen grid
at an angle (the editor writes these itself, `a_form_at_an_angle_is_copied_on_a_grid_of_its_own`)
or a moving vehicle.

[places.rs](../../editor/src/places.rs) states the project's rule:
"Nothing is written beside where the program was started", and every kind
of file has one fixed folder. The brief says the missing names are "saved
in the editor's own folder". The two disagree if "the editor's own folder"
means the folder of the executable.

### 7.2 Data model

#### What a pasted prefab becomes

```rust
// proposed: core/src/spec.rs
pub enum Form { /* ... */ Pasted }

// proposed: core/src/pasted.rs
/// A prefab from outside, as bricks the editor can show.
pub struct Pasted {
    /// the file's name in the imports folder: its content hash, as a mesh's is
    pub name: String,
    pub bricks: Vec<CellBrick>,
    pub specials: Vec<Special>,
    /// per brick, corner bricks first: its colour and what it is made of
    pub colours: Vec<[u8; 3]>,
    pub stuff: Vec<PastedStuff>,
}

/// proposed: material and intensity, kept so a copy writes them back
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct PastedStuff { pub material: u8, pub intensity: u8, pub collision: u8 }
```

A pasted prefab is one form, `Form::Pasted`, a frozen group. It is an
internal form like Imported: not in the Form menu, reached by pasting. Its
prefab file is copied into `places::imports()` under a name made from its
content, as a mesh file is (`import::attach` finds it again from the name
a save records), and a save records only `form = pasted` and
`pasted = <name>`. Saves stay small, a workspace that holds the same
prefab twice keeps one file, and the file is backed up with the saves.

It can be moved, turned by quarter turns, flipped, mirrored, placed on a
grid at an angle, copied, deleted and repainted (a paint mode other than
"As pasted" recolours all of it). It cannot be reshaped: there is no form
to reshape. It takes no part in joins in the first version, because a join
cuts bricks against the other form's solid, and a pasted form has only a
union of boxes, which would need its own distance index (`Model::distance`
is the pattern if it is wanted).

#### The errors

```rust
// proposed: editor/src/paste/error.rs, one enum and one Display for the feature
#[derive(Clone, Debug, PartialEq)]
pub enum PasteError {
    /// the system would not read the file on the clipboard
    File { path: String, why: String },
    TooLarge { bytes: u64, most: u64 },
    /// the bytes are not a .brz the reader accepts; `why` is brdb's own message
    NotPrefab { why: String },
    TooManyBricks { found: u64, most: u64 },
    /// every brick in it is one the editor cannot show
    NothingToShow { kinds: usize, bricks: u64 },
    /// the list of missing names could not be written (the paste still happened)
    Registry { path: String, why: String },
}
```

`impl From<PasteError> for String` at the boundary, as
[mesh/error.rs](../../core/src/mesh/error.rs) does. What was left out is
not an error but part of the result:

```rust
// proposed
pub struct Outcome {
    pub forms: Vec<Placed>,
    /// asset name and how many bricks of it were left out, by count, most first
    pub dropped: Vec<(String, u64)>,
    /// bricks off the microbrick lattice, left out
    pub off_grid: u64,
    /// components (lights, gates' logic, text) not kept
    pub components: u64,
    /// a warning that the registry could not be written
    pub registry: Option<PasteError>,
}
```

#### The registry file

```rust
// proposed: in places.rs
/// The names of bricks pasted prefabs held that the editor could not show,
/// kept across runs. Beside the saved forms, which the pasted prefabs
/// belong to.
pub fn missing_bricks() -> Result<PathBuf, String> {
    Ok(home()?.join("Documents").join(OURS).join("missing-bricks.txt"))
}
```

and a row in the table at the top of `places.rs`: "names of bricks a paste
could not show | `Documents/brickloft/missing-bricks.txt`". This is the
editor's own folder in the sense the rest of `places.rs` uses: the one
place the program keeps that kind of file. The executable's folder is
refused for the reason the module gives (a read-only folder, or one the
player started the program from anywhere). The conflict with the brief's
wording is open question 1.

Format:

- UTF-8, one asset name per line, each line ended by `\n`, no blank lines
  and no comments;
- sorted by byte order (`str::cmp`), duplicates removed;
- a name is 1 to 128 characters of `A-Z a-z 0-9 _ - .`; a line that is not
  is skipped when read (the file may be edited by hand) and not written
  back;
- at most 10,000 names.

On every paste that dropped something: read the file (a missing file is an
empty list), add the new names, sort, remove duplicates, and write only if
the list changed, to `missing-bricks.txt.tmp` in the same folder followed
by `std::fs::rename` over the old file, so a crash mid-write cannot leave
half a list ([std::fs::rename](https://doc.rust-lang.org/std/fs/fn.rename.html)
replaces the destination). Read-merge-write each time, not a list kept in
memory, so two editors open at once lose nothing but a race between their
two writes.

### 7.3 Algorithm

1. **Find the file.** `file_on_clipboard` as now; `MAX_FILE` as now
   (`TooLarge`).
2. **Ours or not.** If the description holds Brickloft forms
   (`store::forms_in`), paste them as today, with removals.md's rules for
   removed forms. Otherwise continue.
3. **Read the bricks.** Every grid's chunks through `brdb`'s chunk reader.
   Refuse over 1,000,000 bricks (`TooManyBricks`), counted from the chunk
   index before any brick is decoded.
4. **Map each brick.** A table built once per paste maps asset index to a
   handler:
   - the nine microbrick assets: a `CellBrick` whose mask is
     `transform_mask(Models::default().local_mask[kind], orientation)` and
     whose extents are the size permuted by the orientation's `perm` (the
     reverse of `Solver::place`); a 24-entry table per kind, made once;
   - the box-shaped procedural bricks whose shape is a plain box with only
     a surface finish (`PB_DefaultBrick`, `PB_DefaultTile`,
     `PB_DefaultSmoothTile`, `PB_DefaultStudded`): a cube of their size,
     counted as "shown as plain boxes" in the message (open question 2);
   - catalogue assets of Part 1 that are confirmed: a `Special`;
   - anything else: dropped and counted under its name.
5. **The lattice.** A microbrick's position is
   $`2\,\mathrm{min} + \mathrm{ext} - 1`$ units, so
   $`\mathrm{min} = (\mathrm{pos} - \mathrm{ext} + 1)/2`$ needs
   $`\mathrm{pos} - \mathrm{ext} + 1`$ even. The
   parity along each axis that most bricks have is taken as the prefab's;
   if it is odd, the whole prefab is shifted by one unit and the shift is
   kept in the form's place (`Placed` holds a place in units), so nothing
   moves in the game. Bricks of the other parity are left out and counted
   (`off_grid`).
6. **Grids.** Bricks of each grid other than the world's become a
   `Pasted` form of their own whose `Spec::grid` and `grid_at` are the
   grid's rotation and location, the same fields a form at an angle
   already has. A moving grid is pasted as a frozen one and said so.
7. **Colours and materials.** Each brick keeps its colour; its material
   and intensity are kept in `PastedStuff`; collision flags are kept;
   components are not, and are counted.
8. **Store.** The file's bytes go to `imports/<hash>.brz` (if not there
   already), and the form records the name.
9. **Message.** One message:
   "Pasted 12,408 bricks. Left out 312 bricks of 4 kinds the editor cannot
   show: B_1x1_Gate_AND (200), B_Flower (100), PB_DefaultRampCrest (10),
   PB_Spike (2). Their names are kept in Documents/brickloft/missing-bricks.txt."
   At most 12 names, then "and N more kinds". If every brick was dropped,
   `NothingToShow`, and still the registry is written.
10. **Registry.** As in 7.2. A failure to write it is added to the
    message, and the paste stands.

Copying a workspace that holds a pasted form writes its bricks with their
kept colours, materials and collision through `brick_for` and
`special_for`, so a prefab pasted and copied back is the same prefab less
what was dropped.

#### Performance

Mapping is a table lookup per brick: a prefab of a million bricks is read
in the time `brdb` takes to decode its chunks. The view already draws
every brick as one instance of ten numbers (40 bytes; see
[bricks.rs](../../editor/src/bricks.rs)), so a million bricks is 40 MB on
the graphics card and one draw call per shape per tile. Large prefabs are
split into tiles as a lawn is (`tiles.rs`), so moving one tile's worth does
not resend the rest. Nothing is fitted or measured: a pasted form's
discrepancy is 0 and its volume is the sum of its bricks'.

### 7.4 Existing modules to reuse

| Module | What is reused |
|---|---|
| [editor/src/brz.rs](../../editor/src/brz.rs) | `read`, `paste`, `file_on_clipboard`, `MAX_FILE`, `asset`, `brick_for` |
| [core/src/orient.rs](../../core/src/orient.rs) | `Models`, `ORIENT`; the inverse of `Solver::place` |
| [core/src/shapes.rs](../../core/src/shapes.rs) | `transform_mask`, `shape_info` |
| [editor/src/store.rs](../../editor/src/store.rs) | `forms_in` for Brickloft's own prefabs |
| [editor/src/import.rs](../../editor/src/import.rs) | `attach`, `listed` and the content-named imports folder |
| [editor/src/places.rs](../../editor/src/places.rs) | `imports`, and the new `missing_bricks` |
| [editor/src/tiles.rs](../../editor/src/tiles.rs), [bricks.rs](../../editor/src/bricks.rs) | drawing large groups by tiles |
| [core/src/mesh/error.rs](../../core/src/mesh/error.rs) | the one-enum, one-`Display` pattern |
| `brdb::assets::brick_sizes::brick_half_extent` | sizes of basic bricks |

### 7.5 How detail scales with size

A pasted prefab is shown as it is; nothing is generated. What scales is
cost: under 100,000 bricks it is one tile set and pastes in well under a
second; up to 1,000,000 it is split into tiles; over that it is refused
with `TooManyBricks`, which names the count and the limit.

### 7.6 Test plan

1. **Every microbrick pose.** A prefab of one brick of each of the 125
   masks, each a different size and place, written by `prefab` without a
   description, pastes as a `Pasted` form with exactly those `CellBrick`s.
2. **Brickloft's own still paste as forms.** The existing round-trip test
   passes unchanged.
3. **Unknown assets.** A prefab of microbricks, two `B_1x1_Round` and
   three `PB_Spike` pastes the microbricks; the outcome lists
   `("PB_Spike", 3)` before `("B_1x1_Round", 2)` (with the catalogue
   unconfirmed); the registry file afterwards holds both names, sorted.
4. **Registry format.** Given a file with duplicates, a blank line, a line
   of 200 characters and a line with a space, a paste that adds a name
   leaves a file of valid names, sorted, without duplicates, ending in a
   newline; pasting the same prefab again leaves the file's bytes and
   modification time unchanged.
5. **Registry failure.** With the folder read-only, the paste succeeds and
   the message names the file it could not write.
6. **Parity.** A prefab shifted by one unit pastes with every brick and a
   place one unit off; a prefab with one brick off the majority parity
   drops that brick and counts it.
7. **Grids.** A prefab with the editor's tilted-arch grid pastes as two
   forms, the second with the grid's rotation.
8. **Colours and materials.** Glass, metal and glowing bricks pasted and
   copied back keep material, intensity and colour.
9. **Limits.** A synthetic index claiming 2,000,000 bricks is refused
   before any brick is decoded.
10. **Timing.** 200,000 microbricks paste in under 1 s in release.

### 7.7 Open questions

1. The brief says the list is kept "in the editor's own folder"; the
   project rule is that nothing is written beside the program. Is
   `Documents/brickloft/missing-bricks.txt` acceptable, or is a folder
   beside the executable wanted despite the rule?
2. Should full-size box bricks (`PB_DefaultBrick` and the tiles) be shown
   as plain boxes, or dropped like every other non-microbrick?
3. Should the registry be visible in the editor (a list under the paste
   message, or an MCP tool), or is the file enough for the user's lookup?
4. Should a pasted group be editable brick by brick (delete or repaint one
   brick), or only as a whole?

---

## Part 8. The barrel

> **Asked for on 2026-11-17,** with an example prefab the user built in
> the game (`Brickadia/Examples/Clipboard_2026-11-17_22-40-29.brz`,
> outside the repo). The design rebuilds that example by rule, so that a
> box of the example's size gives the example, and lets the barrel bulge,
> gain hoops and a bung as it is made larger.

### 8.1 Research summary

#### The example, layer by layer

The prefab was read brick by brick with a dump tool outside the repo.
Each brick's asset, size, direction and rotation was turned into a corner
mask with the tables `orient::Solver` uses. It is 146 bricks in two
colours, all plastic: brown (117, 88, 75) for the staves and the two
heads, dark grey (56, 56, 56) for the hoops. Across its hoops it is 9 by
9 cells and it is 11 tall; across its staves it is 8 by 8, which is the
"8 by 8 by 10" the README quotes.

Its bricks lie on three lattices half a cell apart. The hoops and rims
(80 bricks) are on the world's cells; the staves (48) are moved half a
cell along x and along y; the two heads (18) are moved half a cell up.
Rings of an even and an odd width can share one middle only this way, and
it is what lets the hoops stand half a cell proud of the staves and the
heads sit half a cell into the rims.

| Height, cells | Part | Colour | Across, cells | Bricks | How it is built |
|---|---|---|---|---|---|
| 0 to 1 | rim (head hoop) | grey | 7, with a hole of 5 | 16 | a ring: cubes 3 long on the four sides, and at each corner three 1-cell wedges, which make a 45° side 2 cells long outside and 1 cell long inside |
| ½ to 1½ | floor (head) | brown | 5 | 9 | a disc with each corner cut by one 1-cell wedge, set half a cell up into the rim |
| 1 to 3 | chime | brown | 6 at its foot to 8 at its top | 16 | the bevel of the staves' ends: on each flat side a wedge lying on its side (2 by 1 by 2), on each 2:1 side a triangle-corner wedge (2 by 1 by 2), and on each diagonal a half-outer-corner wedge (2 by 2 by 2) |
| 3 to 4 | quarter hoop | grey | 9, with a hole of 7 | 24 | a ring whose outline turns through a 2:1, a 1:1 and a 1:2 wedge at each corner |
| 4 to 7 | belly | brown | 8, with a hole of 6 | 16 | staves 3 tall: cubes on the flat sides, a 2:1 and a 1:2 wedge outside each corner, a 1-cell wedge inside |
| 7 to 11 | the same four parts, mirrored | | | 24, 16, 9, 16 | |

The barrel is hollow: the staves are one cell thick, and the heads close
it. Its side view, as the widest point of each half layer, is:

| Height | 0 to 1 | 1 to 1½ | 1½ to 2 | 2 to 2½ | 2½ to 3 | 3 to 4 | 4 to 7 | 7 to 11 |
|---|---|---|---|---|---|---|---|---|
| Width, cells | 7 | 6½ | 7 | 7½ | 8 | 9 | 8 | mirrored |

A section through every half layer and a shaded picture of the rebuilt
example were made outside the repo for the user to compare with the game.

Two of its wedges are kinds the furniture code does not name anywhere
today: the triangle corner (`Kind::Tet`) and the half outer corner
(`Kind::HalfOuter`). Both are in [shapes.rs](../../core/src/shapes.rs),
and the lathe fitter already lays half outer corners where two rings meet
in a crease (`fit_lathe`).

#### The round outlines are the user's choice, not the closest fit

Each ring of the example has a plan outline of its own. The table compares
each with the outline the planar fitter gives for a circle of the same
width (`fit_planar` with `brick_cost` 0, run outside the repo), by the
area where each disagrees with a true circle:

| Across | The example's outline | Disagreement, cells² | `fit_planar`'s outline | Disagreement, cells² |
|---|---|---|---|---|
| 5 | corners cut 1 at 45° | 3.36 | squares only | 2.46 |
| 7 | corners cut 2 at 45° | 2.51 | 2:1 and 1:2 | 1.64 |
| 8 | 2:1 and 1:2 | 1.73 | the same | 1.73 |
| 9 | 2:1, 1:1 and 1:2 | 4.71 | 3:1 and 1:3 | 2.64 |

At 8 cells the user's outline is the fitter's. At 5, 7 and 9 it fits a
circle less closely and has more, evener facets: the 9-cell hoop has
twelve sloped sides of nearly one length, where the fitter's has eight,
four of them long. The user judges by eye, so the outlines up to 9 cells
are taken from the example as a table (8.3, step 4), and the fitter is
used only above that.

#### Real barrels

A Bordeaux barrique is 940 to 945 mm long, 550 to 555 mm across the head
and 690 to 695 mm across the bilge
([uncork.biz](https://uncork.biz/tidbits4.aspx)). Its head is 0.80 of its
bilge, and its length is 1.36 times its bilge. The example's ratios are
0.75 (the chime's foot, 6, over the belly, 8) and 1.375 (11 over 8): the
user drew a barrique's proportions.

The names used below are the cooper's
([World Cooperage, "The anatomy of a wine barrel"](https://www.worldcooperage.com/?p=671)).
The **staves** form the sides. The **heads** are the flat ends, held in a
groove cut inside the staves near their ends (the croze). The **chime**
is the bevelled edge the stave ends make, and the **bilge** is the widest
part. Hoops are named by place: head hoops at the ends, bilge hoops
nearest the belly, and quarter hoops between the two. The bung hole is
drilled in one stave, the bung stave, at the bilge. The example has head
hoops (its rims) and one pair of quarter hoops, which is all an 11-cell
barrel has room for.

At furniture scale (4 cm a cell) a barrique is 17 cells across and 24
tall. The example, at 36 by 44 cm, is a small cask, a keg beside a figure
25 cells tall.

### 8.2 Data model

`Kind::Barrel` is `"barrel"` in saves and "Barrel" in the Storage group.
Its usual size is 9 × 9 × 11, the example's.

| Setting | Field | Meaning |
|---|---|---|
| **Hoops** (number) | `count` | pairs of hoops besides the two head hoops; 0 for as many as the length gives (8.3, step 3), at most 4 |
| **On its side** (tick) | `extra` | lying, with its axis along the longer of width and depth |

There are no drop-downs. The seed picks which stave holds the bung and,
from 24 cells across, which staves take the second wood. The colour
numbers are furniture's: `WOOD` for the staves and heads, `PANEL` for the
bung and the second wood, `METAL` for the hoops.

The half-cell offsets need one new field, because a `CellBrick` starts on
a whole cell and every brick of a piece is on one lattice today:

```rust
// proposed: on furniture::Lay and furniture::Model, parallel to `bricks`
/// Per brick, bit k set moves it half a cell up axis k. Empty for every
/// kind but the barrel, which then pays nothing.
pub nudges: Vec<u8>,
```

The file writer adds one game unit along each set axis to the position
`Solver::place` gives (`brick_for` in [brz.rs](../../editor/src/brz.rs)).
The renderer moves the brick's instance by half a cell, and
`Model::distance` moves the point by the opposite half cell before it
asks the brick. Bricks with different nudges are never joined into one,
and a quarter turn of the piece permutes the bits as it permutes the
axes.

Whole cells everywhere would double every step: an 8-cell barrel's hoops
would stand a cell proud, a quarter of its radius, where the example's
stand an eighth. Without the field the design falls back to that (8.3,
step 10). Whether the field is worth carrying through the editor is open
question 1.

The profile is plain data, worked out once per piece:

```rust
// proposed: core/src/furniture/barrel.rs
struct Profile {
    /// across the hoops, the staves at the bilge, and the staves' ends, in cells
    hoops: i32,
    bilge: i32,
    ends: i32,
    /// from the bottom, each stretch of staves: its first and last layer, and how
    /// far in its outline is at its foot and at its top, in cells from the bilge
    stretches: Vec<(i32, i32, i32, i32)>,
    /// each hoop's first layer and height, the head hoops included
    bands: Vec<(i32, i32)>,
}
```

### 8.3 Algorithm

The box is $`W \times D \times H`$. Upright, the barrel's width is
$`d = \min(W, D)`$ and its length is $`L = H`$. On its side, its axis
runs along the longer of $`W`$ and $`D`$, which is then $`L`$, and $`d`$
is the smaller of the other two sides. The barrel is laid upright along z
with its middle on the box's axis, then turned (step 9).

1. **Widths.** The hoops are $`d`$ across. The bilge is a cell less,
   $`B = d - 1`$, with the staves nudged half a cell along both axes
   across. The chime's inset is

   ```math
   c = \max(1, \mathrm{round}(0.1\,B))
   ```

   cells each side, which gives the barrique's head of 0.8 of its bilge,
   so the staves' ends are $`E = B - 2c`$ across. The head hoops are
   $`E + 1`$ across with a hole of $`E - 1`$, and the heads are $`E - 1`$
   across, nudged half a cell into the barrel. For the example's box,
   $`d = 9`$, that is $`B = 8`$, $`c = 1`$, $`E = 6`$, head hoops of 7 and
   heads of 5.
2. **The chime.** The head hoops are the bottom and top layers. Above the
   bottom one, the chime takes the staves out one cell over two layers
   (layers 1 to 3), the example's 1:2 bevel, mirrored at the top.
3. **Hoops along the length.** A hoop is `share(d, 0.06, 1, 3)` layers
   tall (`parts::share`: 6% of the width, from 1 to 3). There is 1 pair of
   hoops under $`L = 16`$, 2 pairs under 40 and 3 from 40, unless
   **Hoops** says otherwise. The quarter
   hoops stand on the chime's top. The bilge hoops stand either side of a
   level belly $`g = \max(3, \mathrm{round}(0.16\,L))`$ layers long, made
   even or odd with $`L`$ so that it is centred. With one pair the
   quarter hoops are the bilge hoops, and the belly runs between them: for
   the example, layers 4 to 7. A third pair stands at the step boundary
   (step 5) nearest the middle of the stretch between quarter hoop and
   bilge hoop. A hoop stands half a cell proud of the staves under it on
   each side and replaces them in its layers, as in the example.
4. **Plan outlines.** A ring or disc of width $`n`$ has the outline
   `circle(n)`. For $`n \le 9`$ it comes from a table: the example's
   outlines for 5, 7, 8 and 9 (8.1), and corners cut 1 and 2 at 45° for
   4 and 6. Above 9 it is the outline `fit_planar` fits to a circle,
   computed once per width and cached, as Part 1 caches round fallbacks.
5. **The bulge.** The other $`c - 1`$ cells of inset lie between the
   quarter hoop and the bilge hoop, as steps of one cell each. The bilge
   is taken as a parabola in the inset, so the boundary after the $`k`$-th
   step, as a share $`s_k`$ of that stretch measured from the quarter hoop,
   is where the parabola has $`c - 1 - k`$ cells left to fall:

   ```math
   s_k = 1 - \sqrt{\frac{c - 1 - k}{c - 1}}, \qquad k = 1, \dots, c - 1
   ```

   The boundaries are rounded to whole layers. Each step is a sloped ring
   one cell deep and as tall as the layers between two boundaries, so its
   pieces are wedges stretched 3, 4 or more to 1: steeper near the ends,
   shallower near the bilge, which draws the bulge.
6. **Laying the staves.** A level stretch is a wall, with `circle(n)`
   outside and `circle(n - 2t)` inside, where the wall's thickness $`t`$
   is the hoop's height of step 3: one cell under 25 across. Its flat runs
   are cubes and its sloped sides upright wedges, each as tall as the
   stretch, as the example's belly is laid. A sloped stretch (the chime or
   a step) is the chamfer `fit_stack::grow` builds between `circle(n)` and
   the outline one cell in: a wedge lying on its side along each flat run,
   a triangle corner under each sloped side, and a corner piece where two
   meet. The example's chime is that chamfer with a half outer corner at
   each diagonal. The stretches between hoops are laid separately, so no
   stave brick reaches into a hoop's layers. Fitting the whole stave body
   with `fit_lathe` was weighed and not chosen: it fits its own circles,
   and so would not give the 7- and 9-cell outlines of the table.
7. **Hoops and heads.** A hoop or head hoop is a ring between `circle(n)`
   and `circle(n - 2)`, one brick tall per hoop height. A head is a disc
   of `circle(E - 1)`. From 16 cells across the heads are laid as boards
   across, alternating `WOOD` and `PANEL`; below that, in one wood.
8. **The bung,** from 12 cells across. Upright, it is a cube of `PANEL`, 1
   cell, or 2 from 24 across, standing half a cell proud of the top head
   at 0.6 of the head's radius from its middle, on a side the seed picks.
   On its side, it is on the bung stave at the middle of the bilge, facing
   up.
9. **On its side.** The bricks are turned a quarter about the horizontal
   axis across the box (`shapes::compose` and `transform_mask`), their
   nudges permuted, and moved so that the bilge hoops rest on the floor.
   From 12 across, two chocks (wedges of `WOOD` 2 cells long, their
   slopes against the barrel) lie under the quarter hoops, so that it
   does not look as if it could roll.
10. **Without nudges.** Every half-cell step becomes a whole cell: staves
    $`d - 2`$ across, hoops a cell proud, the head hoops flush with the
    chime's foot, and heads two cells narrower than that. This is the form
    built until the field of 8.2 exists.

What the rules give, upright:

| Box, across × tall | Bilge | Inset $`c`$ | Ends | Head hoops | Hoop pairs | Steps each end after the chime |
|---|---|---|---|---|---|---|
| 9 × 11, the example | 8 | 1 | 6 | 7 | 1, at layers 3 and 7 | none: belly 4 to 7 |
| 13 × 18 | 12 | 1 | 10 | 11 | 2 | none: belly 7 to 11 |
| 17 × 24, a barrique | 16 | 2 | 12 | 13 | 2 | one of 5 layers (5:1) |
| 24 × 33 | 23 | 2 | 19 | 20 | 2 | one of 9 layers (9:1) |
| 40 × 55 | 39 | 4 | 31 | 32 | 3, each 2 tall | three, of 3, 4 and 7 layers, with the middle hoop between the second and third |

### 8.4 Existing modules to reuse

| Module | What is reused |
|---|---|
| [furniture.rs](../../core/src/furniture.rs) | `Lay::block`, `Lay::piece`, `mask_of`, `shared`; `Kind`, `KINDS` and `GROUPS` gain the barrel |
| [furniture/parts.rs](../../core/src/furniture/parts.rs) | `Room`, `share`, `centred`. `octagon` draws the 7-cell outline (cut 2) but cuts a 5-cell one by 2 where the example cuts it by 1, so the table of step 4 replaces it for the barrel. `ring` is a sloped band round a rectangle, not round enough. |
| [furniture/storage.rs](../../core/src/furniture/storage.rs) | none of its code: the barrel joins its group in the menu and has a file of its own, `barrel.rs` |
| [shapes.rs](../../core/src/shapes.rs) | `Kind::Ramp`, `Kind::Tet`, `Kind::HalfOuter`, `transform_mask`, `compose` |
| [fit_planar.rs](../../core/src/fit_planar.rs) | the circles above 9 cells |
| [fit_stack.rs](../../core/src/fit_stack.rs) | `grow`, for the chime and the steps |
| [editor/src/brz.rs](../../editor/src/brz.rs) | `brick_for`, with the nudge added to its position |

### 8.5 How detail scales with size

| Across | What appears |
|---|---|
| under 5 | a cylinder of whole cells with a dark band at each end |
| 5 to 11 | the example's form: head hoops, a chime, one pair of hoops (two once 16 tall) |
| 12 to 15 | a bung; chocks when on its side |
| 16 to 23 | the bulge, one stretched step each end; heads in boards |
| 24 to 39 | two-cell bungs; staves in two woods; hoops and walls two cells thick from 25 |
| 40 and over | two or more steps each end; three pairs of hoops once 40 tall |

### 8.6 Test plan

1. **The example's box gives the example.** At 9 × 9 × 11: the side
   view's width for every half layer is the table of 8.1; the plan
   outlines of the head hoops, heads, quarter hoops and belly are the
   example's; the count is 146 bricks within 10%; and the kinds used are
   cube, wedge, triangle corner and half outer corner.
2. **Symmetry.** Upright, the set of bricks maps onto itself under the
   mirror across x, across y and across the middle height, nudges
   included.
3. **Same seed, same barrel.** A hash of the bricks, shades and nudges at
   three sizes is pinned.
4. **Detail grows.** Hoop pairs are 1, 2 and 3 at 11, 24 and 55 tall;
   steps each end are 0, 1 and 3 at 9, 17 and 40 across; and at each end
   no step is steeper than the one nearer the end.
5. **No overlap.** Sampled on a grid of a fifth of a cell, no point lies
   in two bricks, though two may share a box.
6. **On its side.** It has the upright barrel's bricks, turned; its lowest
   brick is on the box's floor; and it lies within the box.
7. **Fallback.** With nudges off, no brick has a nudge and test 5 still
   holds.
8. **Time.** 64 × 64 × 88 builds in under 5 ms.

### 8.7 Open questions

1. Should the half-cell nudge (8.2) go through the editor (file writer,
   renderer, distance, turning), or should the barrel keep to whole cells
   and accept hoops a cell proud?
2. The example's hoops are plastic. Should they be the game's metal, as
   `METAL` is written today?
3. Should a new barrel start at the example's size (9 × 9 × 11) or at a
   barrique's at furniture scale (17 × 17 × 24)?
4. Above 9 cells the outlines are the fitter's, which favours the closest
   fit over even facets. Should a cost for uneven facets be added, so that
   large hoops look like the user's 9-cell one?
5. Is an open barrel (no top head), or a barrel on a stand, wanted?

---

## Part 9. The staircase

> **Done on 2026-11-18** (phase 8, stream C, branch `furniture8`), from
> victorian-mansion.md 7.4 and the user's brief of that day.

`Kind::Staircase`, `"staircase"`, in a group of its own, Stairs. It is
built at the figure's scale (25 cells to a player), not furniture's,
since a player is to climb it. Its usual size is 16 × 48 × 32.

| Setting | Field | Values |
|---|---|---|
| Shape | `choice` | Random, Straight, Dog-leg, L-shaped, Spiral; a new staircase is Straight |
| Riser | `count` | 1 to 6 cells; 0 is 2 |
| Balusters and a hand rail | `extra` | on |

The seed picks a carpet runner up the middle of a flight ten cells wide
or more, riser boards or open risers, and round or square newels.

**Riser.** The highest step a player climbs without jumping is
unmeasured (README question 38). The player is 25 cells tall; a riser of
2 is taken as the step such a figure climbs, where Kerr's 7 inches would
be 3. The tread on the walking line follows Kerr's 7 to 11, rounded: 3
for a riser of 2.

**Straight.** The box's depth is the run and its height the rise. The
rise is shared among $`n = \mathrm{round}(\text{rise} / \text{riser})`$
risers as evenly as whole cells allow, and the run among $`n`$ treads, so
the stair climbs exactly its rise. Each tread is a riser and a cell thick,
so that it meets the next face to face; a riser board stands under each
nose; a string runs up each side of a flight four cells wide or more.

**Dog-leg and L.** Two flights, each half the width (the L's, half the
shorter side), with a square landing between them as the first flight's
last tread. The risers are shared between the flights by their runs.

**Spiral.** The straight stair twisted round a post in the largest
square of the plan. The post is an eighth of the width, odd or even as
the square is, and a pole from floor to top. With $`p`$ the post's half
width and $`R`$ the square's, the walking line is at
$`p + \tfrac{2}{3}(R - p)`$, and each tread turns
$`\theta = t / (p + \tfrac{2}{3}(R - p))`$ from the last, $`t`$ being the
tread. A tread is every cell between the post and the rim whose angle
lies in its $`\theta`$, so the treads of one turn cover the ring with no
gap. The whole turn is $`n\theta`$, set by the rise and the riser.

**Balusters and rail.** A baluster at each tread's middle on a railed
side, a rail 12 cells over the tread (half the player's height) stepped
with the treads, and newel posts at the foot and the top. The box holds
the rail, so with balusters the stair climbs 12 cells less than the box
is tall. A dog-leg's second flight is railed on its outer side only, and
a landing along its outer edges.

**Tests** ([tests_grand.rs](../../core/src/furniture/tests_grand.rs)):
the highest tread's top is the rise, with and without a rail, for every
shape and riser; there are as many tread heights as risers; a spiral's
treads cover the ring round its post with no gap, and its post is one
pole from floor to top. The general furniture tests (in its box, no two
bricks in one cell, nothing floating, one seed one piece, every setting
changes it) hold for it as for every kind.

**Not built:** winders on the L, a back stair, ramps for a step too high
to climb (victorian-mansion.md 7.4), and a sloped rail (it is stepped).

