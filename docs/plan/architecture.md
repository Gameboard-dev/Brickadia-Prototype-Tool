# Blueprint: pillars, arch pillars, the three-point arch and the cathedral window

This blueprint covers four pieces of work that share code. Pillars are a new
form. An arch can stand on pillars of its own. The Bézier form is folded
into the Spline form, and a new arch type, shaped by two feet and one
weighted control point, takes over the job of a three-point Bézier. The
cathedral window is a new form whose head is that three-point arch.

All lengths are in cells (microbricks). $`D`$ is a column's lower diameter.

| Part | What it adds | Main recommendation |
|---|---|---|
| [1. Pillars](#part-1-pillars) | `Form::Pillar` | Nine variants: Pier, Tuscan, Doric, Ionic, Corinthian, Solomonic, Clustered pier, Cushion, Papyrus. A square (pilaster) section is a setting on five of them. Roman Doric, Composite and Art Deco are dropped. |
| [2. Arch pillars](#part-2-arch-pillars) | `Spec::piers` | A plain pier is part of the arch's own flat outline, so the arch's pattern runs on down it. A plinth is a box built beside it. A classical column can be chosen in place of the pier, and then carries the arch's colour but not its pattern. |
| [3. The Bézier merge](#part-3-the-bézier-merge) | `ArchType::Conic`, `ArchType::PointedConic`, a mode on Spline | Nothing is lost: the core keeps `Form::Bezier` and its save word, and only the menu entry goes. Old saves and MCP calls load unchanged. |
| [4. The cathedral window](#part-4-the-cathedral-window) | `Form::Window` | Four types: Lancet, Tracery, Perpendicular, Rose. Plate tracery and Y tracery are the small sizes of Tracery, not types of their own. Lead came is 1 cell wide, flush with the glass; the iron lies one cell inside it. |

---

## Part 1. Pillars

**Done** in phase 8 (branch `pillars`, `core/src/pillar.rs`; features.md,
Pillars; algorithm.md §7.16). What changed from this blueprint:

- The orders the user chose when phase 8 began: Papyrus dropped,
  Composite a setting on Corinthian (Ionic-sized scrolls on the
  diagonals over an echinus, distinct from Corinthian by 15% at 24
  across as well as 48), a colonnade (a count and a spacing in
  diameters) and an entablature running across the row (open questions
  1.7.1 to 1.7.4).
- The Solomonic order was built and then dropped at the user's ruling
  (2026-11-18): it "looks structurally unstable and not aesthetically
  pleasing in voxel form". Seven orders are built.
- A fluted shaft does not taper (step 4). Fitted cell by cell against its
  smooth taper it was short bricks of every length; in steps of half a
  cell its flutes broke into bands that did not line up, and the user
  asked for "one vertical segment". Its plan is pushed straight up, and
  it narrows to the capital's neck in a short hollow (an apophyge) above
  the flutes. An untapered round
  shaft is a disc pushed up by `fit_planar`, since `fit_lathe` held its
  radius half a cell off.
- Each slab is measured as it is laid, not the whole afterwards (step
  10), which was five times the laying's time.
- A pattern is not laid on a pillar's square parts (step 9): its parts
  carry colours of their own, as furniture's do. Left for later.
- Test 1.6.2: a Composite capital and a Corinthian pilaster are held to
  their mirror images and not to a quarter turn (see the test's note).
  Test 1.6.3 counts Doric flutes from 24, where they are a cell deep.

### 1.1 Research summary

#### What defines each order

The classical orders differ in five places: the base, the shaft's
proportion, the shaft's taper, the fluting and the capital. Vitruvius gives
the Greek and early Roman rules, and Vignola's *Regola* (1562) the Roman
canon that later builders and textbooks followed. Vignola's figures below
are as quoted in the
[Cyclopedia of Carpentry and Building](https://chestofbooks.com/architecture/Cyclopedia-Carpentry-Building-7-10/The-Roman-Orders.html),
which states them as "the generally accepted standards in Classical Roman
work". Ware's *The American Vignola* (1904) restates Vignola for students;
no free copy could be found, so its figures are not quoted here.

| Order | Height (lower diameters) | Base | Shaft | Capital |
|---|---|---|---|---|
| Tuscan | 7 ([Vitruvius IV.7.2](https://en.wikisource.org/wiki/Ten_Books_on_Architecture/Book_IV); Vignola) | half a diameter tall, a plinth and a torus (IV.7.3) | never fluted ([Cyclopedia](https://chestofbooks.com/architecture/Cyclopedia-Carpentry-Building-7-10/The-Roman-Orders.html)); narrowed by a quarter at the top (IV.7.2) | half a diameter tall: a square abacus as wide as the column's foot over a round echinus (IV.7.3) |
| Greek Doric | 7 in Vitruvius (IV.1.8), originally 6; "about four to eight" in surviving temples ([Britannica](https://www.britannica.com/technology/order-architecture)) | none: stands on the stylobate (Britannica) | 20 flutes with no fillets, so that they meet in "the twenty angles" (IV.3.9), each a shallow hollow (see below) | annulets, a flaring echinus, a square abacus |
| Roman Doric | 8 (Vignola) | "a conventional plinth-and-torus base" (Britannica) | plain or fluted | as the Greek, with a necking ring |
| Ionic | 9 (Vitruvius IV.1.8; Vignola) | Attic or Ionic base, half a diameter tall: two tori with a scotia between ([III.5.1 to 3](https://en.wikisource.org/wiki/Ten_Books_on_Architecture/Book_III)) | 24 flutes with fillets between (III.5.14) | two volutes on the front and back, the capital about half the abacus's width tall (III.5.5); the volute's channel is a twelfth of its height deep (III.5.7) |
| Corinthian | 10 (Vignola) | as Ionic | 24 flutes ([Britannica](https://www.britannica.com/technology/order-architecture)); Vitruvius gives Corinthian columns "the same proportions in all respects as Ionic" but for the capital (IV.1.1), so this design gives them the Ionic flute with fillets | as tall as the column is thick (IV.1.11); two rows of acanthus leaves, then stalks and scrolls (IV.1.12) |
| Composite | 10 (Vignola) | as Ionic | 24 flutes | "Ionic volutes and Corinthian acanthus-leaf decoration" (Britannica) |

Vitruvius narrows the top of a shaft by a sixth for a column up to 15 feet
tall and by an eighth for one of 40 to 50 feet (III.3.12). He names the
swelling of the shaft's middle, *entasis* (III.3.13). Vignola sets the
entablature at a quarter of the column's height in every order and the
pedestal at about a third (the Ionic pedestal is 3 diameters under a column
of 9), as the
[Cyclopedia](https://chestofbooks.com/architecture/Cyclopedia-Carpentry-Building-7-10/The-Roman-Orders.html)
quotes him.

The flutes' sections follow from Vitruvius's constructions. A channelled
Doric flute is "the segment formed by the circumference and the side of the
square" drawn on the flute's breadth $`b`$ (IV.3.9): an arc of the circle
through the square's corners, cut off by one side. Its depth is

```math
d_{\mathrm{Doric}} = \frac{b}{\sqrt 2} - \frac{b}{2} \approx 0.21\,b
```

An Ionic flute is hollowed until "a square placed in it will touch the
corners of the fillets" (III.5.14). A right angle whose corner lies on the
curve and whose arms end at the two edges is inscribed in a semicircle, so
the Ionic flute is a half circle, as deep as half its width.

Four other kinds were weighed:

- Solomonic: "a spiraling twisting shaft like a corkscrew", most often
  under a Corinthian or Composite capital
  ([Wikipedia](https://en.wikipedia.org/wiki/Solomonic_column)); Bernini's
  baldacchino in St Peter's stands on bronze columns of this kind.
- Egyptian papyriform: a shaft that may be ribbed to look like a bundle
  of stems, under a closed bud or an open bell. In the hypostyle hall at
  Karnak, 122 columns have closed bud capitals and the 12 of the central
  aisle open ones ([University of Memphis, Karnak Great Hypostyle Hall project](https://www.memphis.edu/hypostyle/tour_hall/great_columns.php)).
- Romanesque cushion capital: a cube with "the lower portion of the cube
  block cut away to meet the circular shaft"
  ([Wikipedia](https://en.wikipedia.org/wiki/Cushion_capital)).
- Clustered (compound) pier: a central mass with shafts attached, which
  carry the arches and the vault's ribs; the High Gothic *pilier cantonné*
  has four colonettes round a large core
  ([Wikipedia](https://en.wikipedia.org/wiki/Compound_pier)).

#### What survives at brick scale

The swelling of entasis is too small to build. On the Parthenon it is at
most 0.18% of the shaft's height
([Annual of the British School at Athens](https://www.cambridge.org/core/journals/annual-of-the-british-school-at-athens/article/entasis-in-fourthcentury-bc-doric-buildings-in-the-peloponnese-and-at-delphi/7676485E92EF1C10F082817DD1791431)).
A column 60 cells thick and 10 diameters tall swells by about a cell; any
smaller column swells by less. The taper, on the other hand, shows: a sixth
of $`D = 20`$ is 1.7 cells off each side over the upper two thirds, which
the lathe builds as long shallow ramps. The design therefore keeps the
taper and leaves the swell out.

Fluting is decided by two numbers: the spacing round the shaft, which is
$`\pi D / N`$ for $`N`$ flutes, and the depth. A flute shallower than one
cell is a row of single notches, and one narrower than 4 cells cannot hold a
notch with an edge or fillet beside it. A section of each kind was drawn at
the cell grid for this blueprint (script in the scratch folder, not the
repository). The table gives the spacing and depth.

| D | Doric, 20 flutes: spacing, depth | Ionic, 24 flutes: spacing, depth | What the drawn section shows |
|---|---|---|---|
| 16 | 2.5, 0.5 | 2.1, 0.8 | single notches at uneven places round the circle |
| 24 | 3.8, 0.8 | 3.1, 1.2 | notches, still uneven on the diagonals |
| 32 | 5.0, 1.0 | 4.2, 1.6 | every flute a notch a cell deep |
| 40 | 6.3, 1.3 | 5.2, 2.0 | flutes with a visible edge or fillet between |
| 60 | 9.4, 1.9 | 7.9, 2.9 | flutes with a shaped bottom |

The full count of flutes is therefore built from $`D = 32`$. Between 16 and
31 a column gets fewer, wider flutes, as many as keep the spacing at 4
cells or more, in multiples of 4: $`N = 4\lfloor \pi D / 16 \rfloor`$,
which is 12 at 16, 16 at 24 and 20 at 28. A multiple of 4 keeps the shaft
its own image under quarter turns and in both diagonals, which the
symmetry tests need. Below 16 a shaft is plain.

How each candidate comes out:

| Candidate | Distinct at brick scale? | Decision |
|---|---|---|
| Tuscan | Yes: plain shaft, strong taper, round echinus under a square abacus | Keep |
| Greek Doric | Yes: no base, a short heavy shaft, sharp-edged flutes from $`D = 16`$, a flaring echinus | Keep, as **Doric** |
| Roman Doric | Only by a base and one diameter more of height. Unfluted, it is a Tuscan column with a ring under the echinus a cell tall. | Drop as a variant. Doric gets a **Base** setting, off by default; with it the column is built 8 diameters tall. |
| Ionic | Yes from $`D = 12`$: the volutes hang outside the shaft's outline and read at any size that holds one turn | Keep |
| Corinthian | Yes from $`D = 12`$: its capital is a diameter tall, twice a Tuscan's, and bell-shaped | Keep |
| Composite | Its shaft, base and height are the Corinthian's. The capitals differ only in the size of the corner scrolls: Ionic-sized in the Composite, small in the Corinthian. Below $`D \approx 40`$ either scroll is under 8 cells and the two capitals come out the same. | Drop. Open question 1.7.1 offers it as a capital setting from $`D = 40`$. |
| Square pilaster | Yes: flat faces, and the only shaft that can carry a pattern | Keep, as a **Square** setting on Pier, Tuscan, Doric, Ionic and Corinthian, since every order has its pilaster |
| Solomonic | Yes from $`D = 10`$, when the twist stands out 1.5 cells or more | Keep |
| Clustered pier | Yes from $`D = 12`$: a lobed plan of shafts round a core, each shaft at least 3 cells thick | Keep |
| Cushion capital | Yes from $`D = 8`$: one block, square at the top, its lower corners rounded off to the shaft | Keep |
| Egyptian papyriform | Yes from $`D = 10`$: eight convex lobes (the opposite of flutes) and a bud capital | Keep, last in the order of work |
| Art Deco fluted | Its parts are a fluted untapered shaft and a stepped block capital. Both are the Square pier with flutes and a plain stepped cap, so nothing new appears in bricks. | Drop |

A plain **Pier** (a square or round post with a chamfered cap and foot) is
added for the arch pillars of part 2 and for plain work.

### 1.2 Data model

Proposed, in a new module `core/src/pillar.rs`:

```rust
/// proposed
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Order { Pier, Tuscan, Doric, Ionic, Corinthian, Solomonic, Clustered, Cushion, Papyrus }

/// proposed: a pillar's settings, kept in `Spec::pillar`
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Pillar {
    pub order: Order,
    /// a square section: the order's pilaster (Pier, Tuscan, Doric, Ionic, Corinthian only)
    pub square: bool,
    /// fluted (Doric, Ionic, Corinthian; ignored elsewhere and below D = 16)
    pub fluted: bool,
    /// a base under a Doric column, which then has the Roman proportion
    pub base: bool,
    /// a pedestal a third of the column's height
    pub pedestal: bool,
    /// an entablature a quarter of the column's height
    pub entablature: bool,
    /// Solomonic: whole turns of the twist up the shaft
    pub turns: u8,
    /// Clustered: 4 or 8 shafts round the core
    pub shafts: u8,
}
```

It fits into [spec.rs](../../core/src/spec.rs) as the plant and the maze
do. `Form::Pillar` takes one point, the middle of its foot (the bottom of
the base, or of the pedestal). `radius` is half the lower diameter. `rise`
is the column's height from the bottom of its base to the top of its
capital; `None` takes the order's own number of diameters (7 for Tuscan, 7
for Doric, 8 with a base, 9 for Ionic, 10 for Corinthian and Solomonic).
Pedestal and entablature are added below and above, so the dot stays at
the foot of the whole. `turned` lays a pillar on its side, as for any
form. `Spec` gains `pub pillar: crate::pillar::Pillar`, and
[report.rs](../../core/src/report.rs) one line,
`pillar = tuscan,round,plain,nobase,nopedestal,noentablature,3,4`. A save
from before has no such line and reads as the default.

The editor's `FORMS` list in [state.rs](../../editor/src/state.rs) gains
"Pillar". Its panel has the order (a drop-down, in alphabetical order:
Clustered pier, Corinthian, Cushion, Doric, Ionic, Papyrus, Pier,
Solomonic, Tuscan), the diameter and height sliders, a **Natural height**
tick as the arch has, the ticks **Square (pilaster)**, **Fluted**, **Base**,
**Pedestal** and **Entablature** where they apply, a **Turns** slider for
Solomonic and a **Shafts** choice for Clustered. A pillar too thin for its
order says so in the panel (thresholds in 1.5) and is built as the next
simpler thing it can be.

The colour numbers in `Built::shades` are the pillar's parts: 0 shaft, 1
base, 2 capital, 3 pedestal, 4 entablature, 5 the capital's detail (volute
eyes, leaves, the fleuron). A pillar coloured by pattern then shows its
parts, as furniture does.

### 1.3 Generation algorithm

A pillar is a stack of parts. Each part owns a slab of whole cells in
height, and its bricks are laid there by the method that suits its shape.
The parts are then put together, and since no two parts share a cell, the
bricks need no joining.

1. **Proportions.** From $`D`$, the height $`H`$ and the order, work out the
   heights of plinth, base, shaft, capital, pedestal ($`H/3`$) and
   entablature ($`H/4`$), each rounded to whole cells so that they still add
   up to the whole. Each part has a least height (1 cell for a fillet, 2 for
   a torus); if those cannot fit, the part is merged into its neighbour
   (a base with no room for its scotia becomes plinth and torus).
2. **Turned parts** (base, plain shaft, Tuscan and Doric capitals, the
   Corinthian bell, the Ionic echinus) are built by
   [fit_lathe.rs](../../core/src/fit_lathe.rs) from a section in
   (distance from the axis, height). The section is the profile of the
   mouldings: a torus is a half disc, a scotia a hollow, the shaft a
   straight line for its lower third and a straight taper above. As a
   check, such a profile was built with today's Revolve form (a Tuscan-like
   column 20 cells across and 90 tall, drawn with `form_picture`): 828
   bricks, 3.7% discrepancy, in under a second including the drawing, and
   the torus, the necking ring and the taper all read. The Revolve form
   joins its points with a smooth spline, so its fillets were rounded; the
   pillar's own section keeps them square.
3. **Square parts** (a pilaster's shaft and mouldings, abacus, plinth,
   pedestal, entablature) are turned on a square. `fit_lathe` fits each ring
   of its section as an outline and joins rings with the chamfer of
   [fit_stack.rs](../../core/src/fit_stack.rs) (`grow`). Given a square
   outline in place of a circle (the distance from the axis measured as
   $`\max(\lvert x\rvert, \lvert y\rvert)`$), the same code sweeps a
   moulding round a square with mitred corners. This is the one change
   `fit_lathe` needs: a choice of plan, circle or square. The
   furniture's cornices are chamfers alone (algorithm.md, "Mouldings");
   swept by the lathe, a pilaster's mouldings keep their rounded profiles.
4. **Fluted shafts** are fitted cell by cell (`fit_volume` in
   [fit_volume.rs](../../core/src/fit_volume.rs)) from the distance
   function of the tapered round shaft less $`N`$ flutes. The flute is a
   disc in plan (the Doric arc or the Ionic half circle) centred on the
   shaft's surface and narrowing with it. The cell-by-cell fitter lays
   upright ramps along the flutes' sides and stretches ramps along the
   taper (`stretch_ramps`). A taper fitted from outlines, stacked and joined
   by chamfers, would need a new fitter for an outline that is not a
   circle, and is left until the cell-by-cell result has been measured
   against a plain lathed shaft (test 1.6.6).
5. **Solomonic shaft.** The section at height $`z`$ is a disc of radius
   $`R - a`$ whose centre turns about the axis at the distance $`a`$, making
   `turns` whole turns up the shaft: a single-start twist, as a corkscrew
   is. $`a = \max(1.5, 0.12 D)`$. Fitted cell by cell. The lower sixth of
   the shaft is left straight, which is a choice of this design, so the
   twist rises from a plain drum.
6. **Clustered pier.** The plan is a core disc of radius $`0.36 D`$ with 4
   (or 8, from $`D = 24`$) discs of radius $`D/8`$ round it, touching the
   outline of radius $`D/2`$. Gothic shafts do not taper, so the shaft is
   this outline pushed straight up, fitted by `fit_planar` with exact
   upright faces. The base and capital slabs are the same plan grown by a
   cell or two and are fitted cell by cell.
7. **Capitals** that are not turned:
   - **Ionic:** two scrolls whose axis runs from the front of the capital
     to the back. Each is a disc of radius $`v \approx D/4`$ in the plane
     of the front face, pushed through the abacus's depth: that solid is
     also the scroll's side cushion. It is fitted by `fit_planar` and is
     exact. A spiral groove one cell wide and one cell deep is then taken
     out of the front and back faces. The spiral is an Archimedean one, as
     the rug's stems are (`rug_garden` in
     [pattern.rs](../../core/src/pattern.rs)), closing by 2 cells a turn,
     so the line and the gap are each one cell. Its eye is a disc of radius
     $`\max(1, v/8)`$.
   - **Corinthian:** the bell is turned. Two rows of 8 leaves stand on it,
     at the four sides and the four diagonals, the upper row turned half a
     leaf from the lower, as the rug's medallion layers are. A leaf adds to
     the bell's radius a raised blade with a midrib, lobed edges and a tip
     that leans out over its top quarter. The capital slab is fitted cell
     by cell from the bell and leaves together. The corner scrolls are
     small discs at 45 degrees under the abacus, also cell by cell. The
     abacus is a square slab (exact) whose sides are made concave from
     $`D = 32`$.
   - **Cushion:** a box of the abacus's width, cut by a sphere centred on
     the middle of its top face whose radius reaches the shaft's circle at
     the capital's foot. The sphere cuts each face in a half disc, the
     "shield". Box and sphere are both exact distance functions, and the
     result is fitted cell by cell.
   - **Papyrus:** a bulb narrowing to a neck, carrying the shaft's eight
     lobes up into it, under a small square abacus. Five rings bind the top
     of the shaft (turned). The bud is fitted cell by cell.
8. **Entablature.** Architrave, frieze and cornice are square sections
   swept round a rectangle the size of the abacus (step 3). The Doric frieze
   has triglyphs, each three upright bands with two grooves one cell deep;
   the Ionic and Corinthian architrave has three fasciae, each standing a
   cell proud of the one below; the cornice has dentils, blocks one cell
   wide with one-cell gaps, from $`D = 32`$.
9. **A pattern** chosen for the pillar is laid on the square parts only, by
   `pattern_flat_faces` and `pattern_side_faces` in
   [spec.rs](../../core/src/spec.rs), run on each such part's bricks
   before they are put together. A round shaft has no flat face and takes
   none (the same rule as for every curved form: a pattern goes on flat
   faces and a box's sides only).
10. **Measuring.** The pillar's distance function is the union of its
    parts' distance functions, each limited to its slab, and is measured as
    any form is. It is laid out whole and measured afterwards, as the
    pyramid is (`Solid::Pyramid` in spec.rs is the pattern to follow).

<img src="../images/revolve.png" width="320" alt="A vase made by spinning a profile about an upright axis, in a green blend">

*A vase from the existing Revolve form, built by the method of step 2.*

#### Where round and pole bricks come in later

A plain round shaft with no taper, flutes or twist is a cylinder, which a
round or pole brick could be in one piece (the brick abstraction is agent
C's). The place for it is step 2: a shaft part whose section is a constant
circle of a size the game's round bricks come in is laid as a designed
round brick in place of lathed rings. A tapered, fluted or twisted shaft
stays microbricks, since a round brick cannot taper.

### 1.4 Existing modules to reuse

| Module | What is reused |
|---|---|
| [fit_lathe.rs](../../core/src/fit_lathe.rs) | `fit_lathe`, `Lathe`: every turned part, and with a square plan the pilaster's mouldings |
| [fit_stack.rs](../../core/src/fit_stack.rs) | `grow`, `Plan`: the chamfer between rings, already called by `fit_lathe` |
| [fit_volume.rs](../../core/src/fit_volume.rs) | `fit_volume`, `stretch_ramps`, `merge`: fluted, twisted and leafed parts |
| [fit_planar.rs](../../core/src/fit_planar.rs) | `fit_planar`: Ionic scroll discs, the clustered pier's shaft, square slabs |
| [sdf.rs](../../core/src/sdf.rs) | `Field::Revolve` (turned parts), `Field::Plate` (pushed outlines), `Field::Either`, `Field::Without` |
| [spec.rs](../../core/src/spec.rs) | `pattern_flat_faces`, `pattern_side_faces`, `symmetrise`, `check_size`, `Solid::Pyramid` as the laid-out-then-measured route |
| [pattern.rs](../../core/src/pattern.rs) | the Archimedean stem of `rug_garden` for the volute's spiral; `Numbers` for any seeded choice |
| [report.rs](../../core/src/report.rs) | `spec_text`, `parse_spec`: one new line |

### 1.5 How detail scales with size

| $`D`$ (cells) | What is built |
|---|---|
| under 6 | every order is a Pier: a turned post with a one-cell plinth and cap |
| 6 to 11 | Tuscan, Doric and Cushion as themselves; base is plinth and one torus; Ionic and Corinthian fall back to Tuscan with a note in the panel |
| 12 to 15 | Attic base (plinth, torus, scotia, torus); Ionic volutes of one turn; Corinthian bell with two rows of 8 scalloped bumps; Clustered with 4 shafts; Solomonic twist |
| 16 to 31 | fluting with the reduced count $`4\lfloor \pi D/16 \rfloor`$; volutes of 1.5 to 2.5 turns; Corinthian leaves with midrib and lobes from 18; leaf tips leaning out from 24 |
| 32 to 39 | full fluting (Doric 20, others 24); dentils; concave Corinthian abacus; 8 shafts on the Clustered pier from 24 |
| 40 and over | fillets between flutes and shaped flute bottoms; Corinthian corner scrolls with a spiral groove from 48; a fleuron on each side of the abacus |

Heights follow the order: a Tuscan column 20 across is 140 tall, a
Corinthian 60 across is 600, which is within `MAX_SPAN` (1000).

### 1.6 Test plan

1. **Proportions.** For each order at $`D \in \{12, 24, 48\}`$ with natural
   height, the bricks span $`H`$ to within one cell, the base and capital
   slabs are within one cell of their computed heights, a pedestal is
   $`H/3 \pm 1`$ and an entablature $`H/4 \pm 1`$.
2. **Symmetry.** Every round order but Ionic is its own image under a
   quarter turn about the axis and in both diagonals, brick for brick
   (`symmetrise` must report nothing to change). Ionic is its own mirror
   image front to back and side to side.
3. **Flute count.** Take the cells of the shaft's section at mid height and
   count the notches round it: it equals the expected count (20, 24, or the
   reduced count) at $`D \in \{16, 24, 32, 48\}`$, and 0 below 16 or with
   fluting off.
4. **Volute turns.** Along a ray from the eye of each Ionic scroll, the
   number of groove cells crossed equals the expected turns (1 at 12, 2 at
   24, 3 at 48).
5. **Distinctness.** For every pair of kept orders at $`D = 24`$, the
   capital slabs differ in at least 15% of their cells after aligning the
   two at the top of the shaft. A test that builds a Corinthian capital
   with large corner scrolls (Composite) at $`D = 24`$ and $`D = 48`$
   records how far it differs from Corinthian; it is expected to pass the
   15% bar only at 48, which is the reason Composite was dropped.
6. **Fit.** Discrepancy of each order at $`D = 24`$ is under 5%; a plain
   lathed Tuscan shaft has under 2% stepped faces. A fluted shaft's stepped
   share is reported beside the plain one, to decide step 4 of 1.3.
7. **Bounds.** No brick lies outside the abacus's square (or the plinth's,
   whichever is wider), and the shaft's cells all lie within $`D/2 + 0.5`$
   of the axis.
8. **Determinism.** One build on one thread and on all threads gives the
   same bricks in the same order (as `a_build_is_the_same_on_any_number_of_threads`).
9. **Timing.** In release, a Corinthian pillar 40 across, 400 tall, with
   pedestal and entablature, builds in under 1.5 s; 60 across in under 4 s.
10. **Fallback.** An Ionic pillar 8 across builds (as Tuscan) without an
    error and the panel shows its note; a pillar 2 across builds as a Pier.
11. **Saves.** `spec_text` then `parse_spec` returns the same pillar for
    every order and setting; a save with no `pillar` line reads as the
    default.

### 1.7 Open questions

1. Composite as a capital setting on Corinthian from $`D = 40`$, or left
   out entirely?
2. Is Papyrus wanted? It is distinct but serves no planned build; the
   Victorian mansion uses Tuscan, Ionic, Corinthian and Clustered.
3. A row of pillars (a colonnade, with the entablature running along it)
   as a count and spacing on this form, or left to copying the form?
4. The entablature on a lone pillar is a block the abacus's size. Should it
   instead run a set length to each side, so two pillars can carry one
   beam?

---

## Part 2. Arch pillars

**Done** in phase 8 (`core/src/spec/legs.rs`; features.md, An arch on
legs; algorithm.md §7.15). What changed from this blueprint, after the
user's rulings of 2026-11-18:

- `Spec::legs` is `Legs { ground, impost, plinth, column }`; the tick is
  **Pillars to the ground**, with an **Impost** tick, a **Plinth** tick
  and height, and a **Column** drop-down.
- "Uneven" is an arch whose feet are at different heights, or on a grid
  tilted off level, or turned off upright: no legs, and the panel says
  why. Test 2.6.4 tests that refusal in place of piers of two lengths.
- The ground is the floor the editor draws under the other forms (open
  question 2.7.1), not counting the arch itself or other arches on legs,
  and the world's 0 with nothing else there; the floor is drawn at the
  legs' foot.
- A plain pier is the band's stroke run on down (as glass.md asked), not
  a separate rectangle; a rectangle squares the band's end above a
  slanted springing. On a column the band is cut level at the springing.
- A glazed arch on plain piers has glazed walls; on columns, the
  columns, plinths and imposts are frame and only the roof is glazed (the
  open question of glass.md, decided here: a column cannot hold a pane).
- **Filled** is the existing fill tick: on legs it fills down to the
  ground; glazed, it is the arched window, its head barred by a rule
  that awaits the user (`glass::head`).
- An askew arch stands on plain piers alone; an arch of hedge grows its
  hedge down its piers.

### 2.1 Research summary

This part needs no outside research; it rests on how the arch is built.

An arch whose feet line up along x or y lies flat across the grid. `curve`
in [spec.rs](../../core/src/spec.rs) then sends it to `planar`, which
makes a `Region::Stroke` (the band along the arch's curve, `thick` wide) in
the arch's plane and pushes it `depth` cells through the grid. The outline
fitter of section 7.2 of [algorithm.md](../algorithm.md) fits that one
region. A pattern on an arch is laid on the flat faces of that region, the
front and back of the arch, by the tile machinery. A round arch 41 wide,
8 thick and 8 deep laid as bricks (drawn with `form_picture` for this
blueprint) shows level courses across its face, with the curved top and
underside left in the ground colour.

A plain pier under each foot is a rectangle in the same plane, `thick`
wide and `depth` deep, from the ground to the foot. Joined to the band, it
is still one flat outline pushed through the same depth. The pattern then
runs from the pier into the arch with no seam, and nothing in the rule
"a pattern must never reshape a form" is touched, because the pier is part
of the form and the pattern only colours its flat faces.

A plinth is wider than the pier in both directions, so it is not part of
that outline. It is a box, and a box's sides carry the pattern
(`pattern_side_faces`), as below. A round classical column has no flat
faces and cannot carry it.

<img src="../images/pattern-box-sides.png" width="320" alt="A box laid as bricks: bevelled bricks on its top face, and the same bricks laid flat on its sides">

### 2.2 Data model

Proposed:

```rust
/// proposed: pillars under an arch's two feet, kept in `Spec::piers`
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Piers {
    /// the height, in the form's own cells, that the pillars stand on
    pub ground: f64,
    /// how tall the plinth under each is, in cells; 0 for none
    pub plinth: i32,
    /// `None`: a plain pier, part of the arch's outline. `Some`: a column of that order.
    pub order: Option<crate::pillar::Order>,
}
```

`Spec` gains `pub piers: Option<Piers>`, `None` for an arch with no
pillars. [report.rs](../../core/src/report.rs) writes
`piers = none` or `piers = ground,plinth,order`; a save from before has no
line and builds as it did.

The user settled three points on 2026-11-18. The pillars always reach
down to the floor; there is no setting for their length. An **Impost**, a
small ledge where the arch springs from each pier, is an optional tick.
The Pillars tick is greyed out on an arch that is uneven (tilted off
level), with a line saying why.

A glazed arch (the Glass texture's greenhouse) with pillars is a
greenhouse with upright walls: the user wants the walls to come from these
pillars (2026-11-18), so each pier, part of the arch's outline, is glazed
with the same ribs and purlins as the arch above it, and not built solid.

The editor's Arch panel gains a tick **Pillars to the ground**, and under it
**Plinth** (a tick and a height slider) and **Column** (a drop-down: None for
the plain pier, then the orders of part 1 in alphabetical order). The
editor keeps `ground` equal to where the world's floor is in the form's own
cells. On the world's grid that is `-place[2] / 2` (a place is in game
units, two to a cell); on a grid turned about the upright it is found the
same way through `out_of_grid` in [state.rs](../../editor/src/state.rs).
It is set again whenever the form is moved, so raising an arch lengthens
its pillars.

### 2.3 Generation algorithm

1. **Which arches.** Pillars are built under any arch (two feet, three
   points or more) whose two ends are its lowest points' ends: an open
   curve, not a whole circle. A foot at or below `ground` gets no pillar.
2. **Flat arch, plain pier.** In `planar`, after `band_shift`, add for each
   foot a rectangle in the arch's plane: across, from half the thickness
   to one side of the foot to half to the other; up, from `ground` (or the
   plinth's top) to the foot. Where the arch's curve leaves its foot at a
   slant (triangular, parabolic, the new conic), the band's end is cut
   square to the curve, so the rectangle runs up to the height where the
   band's outer edge crosses the pier's outer side and leaves no notch. The
   region becomes the union of the band and the rectangles (a new
   `Region::With(Box<Region>, Vec<Fill>)`, or the existing `Both` extended).
   It is fitted, patterned and measured as before.
3. **Askew arch.** An arch whose feet differ in both x and y is fitted cell
   by cell from `Field::Band`. Its piers are `Field::Plate` prisms (the
   rectangle turned to the arch's direction, pushed up from `ground`),
   joined by `Field::Either`. A pattern is not laid on such an arch now,
   and the piers do not change that.
4. **Plinth.** For each pier, a box `plinth` cells tall whose footprint is
   the pier's grown by $`\max(1, \mathrm{round}(\mathrm{thick}/6))`$ on
   every side. It is built by the Cube form's own code (`cube::cube` in
   [spec/cube.rs](../../core/src/spec/cube.rs)) with the arch's pattern,
   so its top and sides are patterned by the two existing passes, and its
   bricks are added to the arch's. The pier stands on its top, so no cell
   is built twice.
5. **Column.** With an order chosen, each foot gets a pillar of part 1
   whose diameter is the smaller of `thick` and `depth`, whose foot is the
   plinth's top (or `ground`) and whose capital's top is the foot's
   height. A round arch springs level from its feet, so its band starts
   exactly there. Under a slanted springing a one-cell square impost block
   the band's width fills the gap. A diameter below the order's least
   falls back to the plain pier, and the panel says so. The column takes
   the arch's colour; the arch's pattern goes on the arch, the plinths and
   any square part of the column, but not on a round shaft.
6. **Hedge.** An arch built as hedge (`Spec::hedged`) grows its hedge over
   the union of band and piers, as `hedge_over` grows it over the band now.
   Plinths and columns are not offered with hedge.
7. **Mirror and symmetry.** The piers are added after the curve is
   mirrored, so a mirrored arch has mirrored pillars, and a symmetric arch
   is fitted symmetrically as before.

#### Feet at different heights

Each pillar runs from its own foot to the ground, so the two differ in
length by exactly the difference between the feet. A foot below the ground
has none.

#### A grid at an angle

A form on a tilted grid is fitted in its own grid
and turned as a whole when it is placed. Turned only about the upright,
the grid's own "down" is the world's and pillars are built as above. Tilted
any other way, a pillar along the grid's down would lean, and one cut off
at the world's floor would end in a slope that bricks on that grid can only
make as steps. The tick is therefore greyed out on such a grid, with a
tooltip saying why.

### 2.4 Existing modules to reuse

| Module | What is reused |
|---|---|
| [spec.rs](../../core/src/spec.rs) | `planar`, `band_shift` (the half-cell shift the piers must share), `curve`, `hedge_over`, `pattern_flat_faces`, `pattern_side_faces`, `mirrored` |
| [spec/cube.rs](../../core/src/spec/cube.rs) | `cube`, `sides`: the plinths |
| [sdf.rs](../../core/src/sdf.rs) | `Region`, `Fill`, `Stroke`, `Field::Plate`, `Field::Either` |
| [curves.rs](../../core/src/curves.rs) | `arch`: where the feet are and which way the curve leaves them |
| core/src/pillar.rs (part 1) | the column, when an order is chosen |
| [panel.rs](../../editor/src/panel.rs), [state.rs](../../editor/src/state.rs) | the Arch section of the panel; `on_own_grid` and `out_of_grid` to decide whether the grid is level |

### 2.5 How detail scales with size

The pier is as wide and deep as the arch's band, so it scales with it. A
plinth needs 2 cells of height to show; below that the tick does nothing
visible and the slider starts at 2. A column follows part 1's table with
$`D = \min(\mathrm{thick}, \mathrm{depth})`$: under 6 it is a pier, from
12 an Ionic or Corinthian column shows its capital, and so on. A brick
pattern needs at least one whole brick and mortar across the pier's face
(about 6 cells at pattern size 2) to show as courses; narrower, the pier's
face is a column of half bricks, which is what a real narrow pier shows.

### 2.6 Test plan

1. **Reach.** For a round arch with feet at height 30 and `ground` 0, the
   lowest cell of each pier is at 0 and the pier's footprint is exactly
   `thick` by `depth`.
2. **One outline.** The arch with piers has no cell held by two bricks (the
   existing overlap check), and no brick ends at the foot's height on the
   piers' outer sides: a brick of the pier's face runs on into the band,
   which shows the two were fitted as one outline and not stacked.
3. **Pattern carries.** With the bricks pattern and mortar, the cells of a
   pier's face hold both the mortar's colour number and at least two
   bricks' numbers, and the mortar course at the springing height runs
   unbroken from the pier into the arch.
4. **Uneven feet.** Feet at 30 and 24 give piers whose heights differ by 6.
5. **No pier below ground.** A foot at or below `ground` gets no bricks
   below it.
6. **Plinth.** The plinth's bounds are the pier's footprint grown by the
   margin on each side and `plinth` tall; with a pattern, its four sides
   carry more than one colour number.
7. **Column.** With Tuscan chosen, every cell straight under the band's
   foot down to the column's capital is built (no gap), and the column's
   axis is under the foot to within half a cell.
8. **Symmetry.** A symmetric arch with pillars and plinths is still its own
   mirror image brick for brick.
9. **Grid.** On a grid tilted 20 degrees about x the editor refuses the tick
   (a state test); turned 30 degrees about z it builds.
10. **Old saves.** Every arch save in the test fixtures, with no `piers`
    line, builds the same bricks as before.

### 2.7 Open questions

1. Should "the ground" be the world's floor (z = 0), or the floor the
   editor draws under the lowest form (`floor_gap`), which moves?
2. Should the pier carry an impost (a projecting moulding where the arch
   springs) as a setting?
3. On a tilted grid: grey the tick out (proposed), or build pillars along
   the grid's own down to the height of the lower foot's floor?

---

## Part 3. The Bézier merge

### 3.1 Research summary

#### The rational quadratic Bézier is a conic

A rational Bézier curve gives each control point a weight
([Sederberg, *Computer Aided Geometric Design*, BYU course notes, §2.9](https://scholarsarchive.byu.edu/facpub/1/)).
With three points $`P_0, P_1, P_2`$ and weights $`1, w, 1`$:

```math
C(t) = \frac{(1-t)^2 P_0 + 2wt(1-t) P_1 + t^2 P_2}{(1-t)^2 + 2wt(1-t) + t^2}
```

Sederberg (§1.6.1) classifies a conic in this form by its denominator
written as $`d_0 + d_1 t + d_2 t^2`$: it is a hyperbola when
$`d_1^2 - 4 d_0 d_2 > 0`$, a parabola when it is 0, and an ellipse when it
is negative, because those are the cases where the curve goes to infinity
at two values of $`t`$, at one, or never. Here the denominator is
$`1 + 2(w-1)t + 2(1-w)t^2`$, and

```math
d_1^2 - 4 d_0 d_2 = 4(w-1)^2 + 8(w-1) = 4\,(w^2 - 1)
```

So $`w < 1`$ gives part of an ellipse, $`w = 1`$ a parabola and $`w > 1`$ a
hyperbola. With end weights $`w_0, w_2`$ other than 1 the same sum is
$`4(w_1^2 - w_0 w_2)`$, and scaling the weights by $`b^i`$ leaves the curve
unchanged (§2.13), so any three-point rational Bézier is the same curve as
the one with weights $`1, w_1/\sqrt{w_0 w_2}, 1`$.

A circular arc of angle $`\theta`$ has its middle point where the end
tangents meet and $`w = \cos(\theta/2)`$ (§2.12, figure 2.20). Sederberg
adds that "the degree two case has trouble when θ approaches 180° since P1
moves to infinity". A semicircle cannot be one rational quadratic piece.

For an arch with feet at $`\pm h`$ and the control point at height $`H`$
above their midpoint, the crown is $`C(1/2)`$, at height

```math
s = \frac{w\,H}{1 + w}
```

which gives the control's height for a wanted rise: $`H = s(1+w)/w`$.

#### How the six arch types relate to it

The curves were compared numerically (script in the scratch folder).

| Arch type | As a three-point conic | Exact? |
|---|---|---|
| Round, rise under half the span (segmental) | control where the feet's tangents meet, $`H = h \tan\alpha`$, $`w = \cos\alpha`$, $`\alpha`$ the half angle | yes |
| Round, rise of half the span (semicircle) | $`w \to 0`$, control at infinity | no |
| Pointed (two-centred) | two conics meeting at the apex; one conic cannot have a point. The best single conic misses an equilateral arch 20 wide by 0.66 cells, and the miss grows with the span | only as two halves |
| Triangular | the limit $`w \to \infty`$ | no, only approached |
| Elliptical (half an ellipse, upright at the feet) | upright tangents at both feet are parallel, so the control is at infinity; $`w < 1`$ gives elliptical arcs of less than half | no |
| Parabolic | $`w = 1`$, $`H = 2s`$ | yes |
| Catenary | best $`w`$ from 0.38 (rise equal to the span) to 0.87 (rise a quarter of it); misses by 0.5 cells at span 100 and rise 100, 0.1 at span 100 and rise 50, against 3.8 and 1.5 cells for the parabola | close, not exact |

How sharp the crown is depends on $`w`$. With feet 20 apart and rise 20,
the crown's radius of curvature falls from 3.3 cells at $`w = 0.5`$ to 1.0
at $`w = 4`$ and 0.3 at $`w = 16`$. Below about a cell the crown is a point
to the eye, but the sides are then nearly straight: a high weight makes a
triangle, not a Gothic arch.

The three-point conic therefore replaces none of the six types, and old
saves keep naming them. What it adds is an arch whose crown can stand off
the middle, and one control between round, parabolic and near-triangular.
The window of part 4 needs a pointed head, which one conic cannot make, so
the new type comes in two forms:

- **Conic:** feet $`A, B`$, a control point $`C`$ off the curve, and the
  weight $`w`$.
- **Pointed conic:** feet $`A, B`$ and the apex $`T`$ on the curve. Each
  half is a conic from a foot to the apex. Its control is where the upright
  through the foot meets the tangent at $`T`$ of the circle that is upright
  at the foot and passes through $`T`$ (the circle of a two-centred arch,
  centred on the springing line). Its weight is $`k\cos(\theta/2)`$, where
  $`\theta`$ is that circle's angle from foot to apex. At $`k = 1`$ the
  halves are exactly the two arcs of the existing Pointed type; $`k > 1`$
  straightens them towards the triangle and $`k < 1`$ fills the shoulders.
  For the equilateral arch, $`\theta = 60^\circ`$ and the circular weight
  is $`\cos 30^\circ \approx 0.866`$.

#### What the Bézier form is today

| Feature | Where | Kept by the merge? |
|---|---|---|
| any number of points, 2 or more, as one curve of degree $`n-1`$ | `rational_bezier` in [curves.rs](../../core/src/curves.rs) | yes: the same function builds Spline's Bézier mode |
| a weight per point, 0.1 to 8 on a logarithmic slider, 1 where missing | `Spec::weights`; the `BEZIER` arm of [panel.rs](../../editor/src/panel.rs); `bezier_pull` in help.json | yes: the sliders show in Bézier mode |
| open only (`curve(..., false, ...)`; no Closed tick) | `solid_as_made` in spec.rs | yes: Closed is hidden in Bézier mode |
| band, tube, fill, depth, thickness, added points (pulls), mirror, patterns and stones | the shared `curve` | yes: unchanged code |
| not offered as hedge (`Spec::hedged` is Arch only) | spec.rs | unchanged |
| starting points: three, the middle one 12 up, weights 1 | `usual_points(BEZIER, ...)` in state.rs | yes, used when the mode is chosen with no points |
| a new point is given weight 1; removing one drops its weight | `add_point`, `remove_point` in state.rs | yes |
| dragging locked to y = 0 | `Lock::Axis(1)` for SPLINE, BEZIER, REVOLVE | yes |
| save word `bezier` and a `weights` line | `form_name`, `parse_spec` in report.rs | yes, unchanged |
| MCP: form `bezier`, setting `weights`, `move_point` mentions it | [mcp_tools.json](../../editor/src/mcp_tools.json), `changed` in [mcp.rs](../../editor/src/mcp.rs) (every setting passes through `parse_spec`) | yes; the descriptions are reworded |
| its own menu entry | `FORMS`, `BEZIER` in state.rs | no: this is the one thing removed |

One thing shares the field: a plant set down by Randomize keeps a marker in
`weights` (`MADE` in state.rs). Since `weights` stays as it is, the merge
does not disturb it.

### 3.2 Data model

In [curves.rs](../../core/src/curves.rs), proposed:

```rust
/// proposed additions
pub enum ArchType {
    Round, Pointed, Triangular, Elliptical, Parabolic, Catenary,
    /// two feet and a weighted control point: a rational quadratic Bézier
    Conic,
    /// two feet and the apex: two conic halves meeting in a point
    PointedConic,
}
```

`Form::Arch(ArchType::Conic)` and `Form::Arch(ArchType::PointedConic)`
take three points in curve order: foot, control (or apex), foot. Their
weight is `weights[1]` (`weights` is `[1, w, 1]`, read as Bézier weights,
so a Conic arch is exactly the three-point Bézier through the same points).
For PointedConic `weights[1]` is $`k`$. `rise` is not read. Their save words
are `arch conic` and `arch pointedconic`, from the existing
`format!("{kind:?}").to_lowercase()`.

`Form::Bezier` stays in the core, with its save word. The editor's menu
loses `"Bézier"` and the constant `BEZIER`; the Spline entry gains a
drop-down, **Curve**: "Through the points" (`Form::Spline`) or "Pulled
towards the points" (`Form::Bezier`), kept beside the menu index as the
arch type is (`State::arch`). `form_index(Form::Bezier)` returns `SPLINE`,
and `full_spec` maps SPLINE to one or the other by the drop-down.

The Arch panel lists the two new types after the six. Choosing Conic turns
the two feet and rise into three points: the control is set where the
current curve's end tangents meet, or at twice the rise over the middle
with $`w = 1`$ when they do not meet. Choosing Pointed conic sets the apex
at the current crown with $`k = 1`$. A **Fullness** slider (0.1 to 8,
logarithmic) sets $`w`$ or $`k`$. The middle dot is `Handle::Point(1)`; for
Conic the lines from each foot to the control are drawn as a guide, since
the control is off the curve. Natural height and adding or removing points
are not offered for these two types (`has_rise` is false). The askew-arch
warning reads the first and last points, as it already does.

### 3.3 Algorithm

1. `solid_as_made` builds `Form::Arch(ArchType::Conic)` with
   `rational_bezier(&points[..3], &[1.0, w, 1.0])`, and its plane's normal
   from the cross product of the two legs, as `circle3` does. A control
   point in line with the feet is refused ("the control point is in line
   with the feet").
2. `PointedConic`: for each half, find the circle centred on the line
   through the foot level with it that passes through the apex (the
   construction `arch` already uses for `Pointed`); take its tangent at
   the apex; intersect with the upright through the foot for the control;
   compute $`\theta`$ and the weight $`k\cos(\theta/2)`$; flatten
   `rational_bezier` for the half. The right half is joined to the left at
   the apex. An apex lower than a semicircle's height is raised to it, as
   `Pointed` already does (`s.max(h * 1.001)`).
3. Both go through `curve` as every arch does, so band, tube, fill,
   patterns, hedge, mirror and the pillars of part 2 all apply.
4. Nothing is migrated. A save or MCP call naming `bezier` builds
   `Form::Bezier` as before and opens in the Spline entry with "Pulled
   towards the points" chosen.

### 3.4 Existing modules to reuse

| Module | What is reused |
|---|---|
| [curves.rs](../../core/src/curves.rs) | `rational_bezier`, `flatten`, `dedupe`, `arch` (the two-centred construction), `ARCH_TYPES` |
| [spec.rs](../../core/src/spec.rs) | `solid_as_made`, `curve`, `hedged` |
| [report.rs](../../core/src/report.rs) | `form_name`, `parse_spec` (the arch word is already read from `ARCH_TYPES`) |
| [state.rs](../../editor/src/state.rs) | `FORMS`, `ARCHES`, `form_index`, `full_spec`, `usual_points`, `has_rise`, `add_point`, `remove_point` |
| [panel.rs](../../editor/src/panel.rs) | the `BEZIER` weight sliders, moved under Spline's Bézier mode |

### 3.5 How detail scales with size

A curve has no detail of its own to add. One effect of size matters: a
crown's radius of curvature is a fixed share of the span for a given
weight, so the weight at which a crown looks pointed falls as the arch
grows. At span 20 and rise 20, $`w = 4`$ gives a crown radius of one cell;
at span 200 the same weight gives ten. The Fullness slider's tooltip should
say that a Gothic point needs Pointed conic, not a high weight.

### 3.6 Test plan

1. **Same curve as Bézier.** A Conic arch with points $`A, C, B`$ and
   weight $`w`$ has the same path, point for point, as `rational_bezier`
   with weights `[1, w, 1]`.
2. **Round.** For a segmental round arch (span 40, rise 12), every point of
   the Conic path with the tangent control and $`w = \cos\alpha`$ lies
   within $`10^{-9}`$ of the Round arch's circle, and the two build the same
   bricks.
3. **Parabolic.** $`w = 1`$ and $`H = 2s`$ give the Parabolic arch's path to
   within $`10^{-9}`$.
4. **Pointed.** PointedConic with $`k = 1`$ and the apex at the equilateral
   height matches `Pointed` to within $`10^{-9}`$ and builds the same bricks.
5. **Conic type by weight.** The denominator's discriminant has the sign
   of $`w - 1`$ for $`w \in \{0.5, 1, 2\}`$; the crown is at
   $`wH/(1+w)`$.
6. **Normalised weights.** Three-point Béziers with weights $`(2, 3, 8)`$
   and $`(1, 3/4, 1)`$ have the same path.
7. **Old saves.** Fixture saves of Bézier forms (3 points; 5 points with a
   tube; filled; with pulls) parse to `Form::Bezier`, build the same bricks
   as the stored hashes, open in the Spline entry in Bézier mode, and are
   written back word for word.
8. **MCP.** `add_form` with `form: bezier` and `weights` still works (the
   existing test at mcp.rs's list of forms keeps `"bezier"`), and the
   workspace reports `bezier`.
9. **Refusals.** A Conic arch with the control in line with the feet is
   refused with its message; a PointedConic apex below the feet is raised.
10. **Plants.** A plant set down by Randomize keeps its `MADE` marker
    through a save and load.

### 3.7 Open questions

1. Is Parabolic still wanted in the arch list, now that Conic at $`w = 1`$
   is the same curve? Old saves would keep loading either way.
2. Should Spline's Bézier mode offer Closed? A closed single Bézier returns
   to its first point with a corner there.
3. Should the Bézier mode's starting points become a Conic arch when the
   ends are level (a button "Make it an arch")?

---

## Part 4. The cathedral window

### 4.1 Research summary

#### How a window is made

A medieval window is three materials. Stone forms the opening and its
tracery. Glass is cut in pieces, painted, and set in lead came, strips of H
section whose two channels take the edges of two neighbouring pieces. Iron
carries the leaded panels. Came is "based on a variation of the letter H
and ranges from 1/8" (3.2mm) wide to 1½" (38mm)" (US National Park
Service, [Preservation Brief 33](https://www.nps.gov/orgs/1739/upload/preservation-brief-33-stained-leaded-glass.pdf)),
which also notes that round bars were used "since the Middle Ages". The
ironwork set into the masonry is the *ferramenta*: horizontal saddle bars
to which panels are tied, upright stanchions, and the armature, a frame of
bars used until the late thirteenth century
([York Glaziers Trust, illustrated glossary](https://yorkglazierstrust.org/resources/illustrated-glossary/)).

The pieces are small next to the lead. York Minster's Five Sisters window
is five lancets, each 16.31 m high and 1.56 m wide, holding 100,000 pieces
of grisaille glass between them
([Wikipedia](https://en.wikipedia.org/wiki/Five_Sisters_window)). That is
about 20,000 pieces to a lancet of 25 square metres, or pieces about 3.6
cm across, roughly six times the width of a 6 mm lead. In bricks the lead
cannot be thinner than one cell, so a piece six times the lead's width
would be 6 cells, and a lancet 43 such pieces across would be 260 cells
wide. Windows here are much smaller, so the pieces are fewer and larger
in proportion to the window, and the leads heavier in proportion to the
pieces, than in real glass. The density slider sets that proportion.

#### Colour

Red and blue dominate Romanesque and Gothic glass; ruby red was flashed
(a thin red layer on clear glass) because the colour was too dense to use
alone; a clear yellow was hard to make until silver stain, whose earliest
datable use is 1313
([Wikipedia, Medieval stained glass](https://en.wikipedia.org/wiki/Medieval_stained_glass)).
Britannica notes "ruby, green, yellow, and violet glass" in the Augsburg
prophets ([Britannica, stained glass, subject matter](https://www.britannica.com/art/stained-glass/Subject-matter)).
Grisaille is pale glass painted with foliage, used for whole windows such
as the Five Sisters.

#### How windows are composed

The narrative window of the twelfth century is "a series of medallions
painted with pictorial subjects", first used widely at Saint-Denis about
1140 to 1144 (Britannica). Large single figures stand in clerestory
windows, as the Apostles at Bourges and the Virgin in Chartres's choir
(Britannica). Later Gothic windows place a figure under a painted canopy.

The tracery types, in order of date
([Wikipedia, Tracery](https://en.wikipedia.org/wiki/Tracery)):

| Type | Date | What it is |
|---|---|---|
| Lancet | late 12th to late 13th c. | a tall narrow pointed light |
| Plate | 12th c. | lights pierced through a thin wall of stone |
| Bar | from Reims, about 1215 | thin stone bars divide the lights |
| Y | about 1300 | the mullion branches in a Y, usually two lights |
| Intersecting | about 1300 | mullions branch without capitals and cross towards the head |
| Geometrical | late 13th c. | bar tracery of foiled arches and circles |
| Curvilinear (flowing), reticulated, flamboyant | late 13th to 15th c. | ogee shapes, nets of them, and flame-shaped openings |
| Perpendicular (panel) | from the mid 14th c., England | upright mullions crossed by transoms in a grid |
| Rose | about 1230 to 1350 (Rayonnant) | a circle of radiating lights |

#### Which types are distinct in bricks

| Type | In bricks | Decision |
|---|---|---|
| Lancet | one light, tall: a head and two jambs, the whole height for the glazing | **Lancet** |
| Plate | lights and an oculus cut through a stone plate; needs no thin bars, so it is what tracery can be when there is too little room for bars | the small sizes of **Tracery** |
| Y and intersecting | the Y is intersecting tracery with two lights | one style within **Tracery** |
| Geometrical | foiled circles need a circle 10 cells across or more to show their cusps | a style within **Tracery** from 48 cells wide |
| Curvilinear, reticulated, flamboyant | an ogee needs room for its S curve and two bar widths; below about 96 cells wide these come out as geometrical tracery with a few teardrops. The three differ from each other in arrangement more than in parts. | one style, **flowing**, within **Tracery** from 96 cells wide |
| Perpendicular | upright and level bars: the grid's own directions, so it is exact and very unlike the others | **Perpendicular** |
| Rose | a circular outline and radial bars: needs its own outline | **Rose** |

Four types: Lancet, Tracery, Perpendicular and Rose.

### 4.2 Data model

> **Changed on 2026-11-17.** The user asked for the window as a furniture
> kind sized by its box, with a head setting (Arched with a Pointiness
> slider, Sloped, Flat), a lattice-density slider, and glass that is one
> colour when small, abstract at medium size and a church picture when
> large. The four kinds and the rose window are dropped. The README's
> "Decisions at the end of phase 1" gives the whole decision. The glass
> material, colour sets, lead and tracery drawing below still apply; the
> `Form::Window` struct does not.

The window is a form of its own, `Form::Window`, in the Forms menu beside
Arch and Pillar, built by a new module `core/src/window.rs` (with
`window/tracery.rs`, `window/glazing.rs`, `window/lead.rs`). It is not a
furniture kind because its head is shaped by the three-point arch's dots,
and furniture has only a box. The Victorian mansion will call the module's
`Model::new` with an outline, as it will call the furniture.

```rust
/// proposed
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Kind { Lancet, Tracery, Perpendicular, Rose }

/// proposed
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Glazing { Plain, Quarries, Grisaille, Medallions, Figures }

/// proposed: a window's settings, kept in `Spec::window`
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Window {
    /// `None`: the seed picks
    pub kind: Option<Kind>,
    pub glazing: Option<Glazing>,
    /// how many lights; 0 for as many as the width suits
    pub lights: u8,
    /// lead and iron: 0 the fewest lines the design allows, 100 the most
    pub density: u8,
    /// the head: false for Conic, true for Pointed conic (part 3)
    pub pointed: bool,
    /// how far the upright sides run below the springing, in cells
    pub sill: f64,
    pub seed: u64,
}
```

Its points are the arch's: left springing, control (or apex), right
springing, with `weights[1]` the head's weight. A Rose window takes one
point, its centre, and `radius`. `depth` is the window's depth through the
wall. The window lies in the x-z plane facing y, and `turned` and the grid
turn it as any form. [report.rs](../../core/src/report.rs) writes
`window = kind,glazing,lights,density,pointed,sill,seed`.

#### Glass in the game

The core says nothing about materials. It numbers each brick's part in
`Built::shades`, and the editor decides what that part is in the game
(`stuff_of` and `furniture_stuff` in [brz.rs](../../editor/src/brz.rs)):
water and ice are written as `brdb::assets::materials::GLASS` with
intensity 6 and 3 (`WATER_INTENSITY`, `ICE_INTENSITY`), water with its
collision off. The window's numbers are, proposed:

| Number | Part | In the game |
|---|---|---|
| 0 | stone | plastic, solid |
| 1 | iron (bars, armature) | plastic, solid, near black |
| 2 | lead came | plastic, solid, dark grey |
| 3 to 10 | glass colours 1 to 8 | `GLASS`, intensity `GLASS_INTENSITY`, solid |

`brz.rs` gains `Stuff::Glass` and a `window_stuff(spec)` that reads the
numbers as `furniture_stuff` reads furniture's (building the window again to
look them up, since the prefab's bricks carry colours and not numbers).
`GLASS_INTENSITY` is to be set by looking in the game: the comment beside
`WATER_INTENSITY` records that whether a higher intensity is more or less
see-through is not known.

[paint.rs](../../editor/src/paint.rs) gains colour sets for the window by
name, as pictures have theirs: **Early Gothic** (deep blue, ruby, green,
murrey, gold, white, pale blue, amber), **Decorated** (more white and
silver-stain yellow), **Grisaille** (greenish whites with a few strong
colours for bosses and borders).

### 4.3 Generation algorithm

The window is drawn as the rug is: a rule gives a part for any place, the
large elements are decided first, and sizes decide which elements there is
room for. The rule is the cartoon, the name glaziers give the full-size
drawing.

1. **Outline.** The opening is the jambs from the sill to the springing and
   the head above (part 3's Conic or Pointed conic), or a circle for a Rose.
   It is fitted as a filled outline by `fit_planar`, so the head's edge is
   long sloped bricks. All of that edge is stone.
2. **Kind and counts.** The seed draws, in a fixed order, the kind (if not
   set), the number of lights (from the width, see 4.5), the tracery style
   allowed at that size, the glazing programme, the medallion shape
   (circle, quatrefoil, lobed square) and which colour set's slots go where.
   A choice that does not fit the size is replaced by the nearest that
   does, as the small rug replaces its parts.
3. **Stone.** The tracery is a set of curves: the frame inside the outline,
   mullions, each light's head (the window's head scaled to the light, so a
   pointed window has pointed lights), and in the head the circles,
   foils, teardrops or panels of the style. Stone is the band within half a
   bar width of any of these curves, the "band of a distance measure" the
   rug draws its outlines with. Below 24 cells of window width there are
   no bars, only the solid plate of plate tracery round its openings; bars
   are 2 cells wide from 24 and 3 from 96, and the frame is a cell wider
   than the bars. A foil is a ring
   of discs inside a circle, and the cusps are the stone left between them.
   A geometrical circle sits tangent to two lights' heads and the main head;
   its centre is found by halving, as the catenary's constant is.
   Perpendicular bars run straight up from sill to head and across at the
   transoms.
4. **Glazing.** Inside each light the programme draws colour regions:
   - *Plain:* one colour per light.
   - *Quarries:* diamonds of lead at 45 degrees, which a tile cut on its
     diagonal draws exactly, with a border of a second colour.
   - *Grisaille:* pale glass, with leads forming interlaced bands (the
     medallions pattern's bands of a distance measure, folded into the
     light), and a small coloured boss where bands cross.
   - *Medallions:* a border strip; a ground of small squares or lozenges in
     two colours by turns; a stack of medallions of the drawn shape, each
     ringed by a band of another colour; inside each, a rosette (the rug's
     `bloom`) or, from 24 cells across, a standing figure.
   - *Figures:* one standing figure per light: a halo (yellow ring), a face
     (pale), a robe and a mantle (two colours, the mantle across it on the
     diagonal), feet, a ground of a diaper of two colours, and above it a
     canopy (a white gable with yellow pinnacles). The shapes are distance
     functions, so they are drawn at any size; a figure needs a light 16
     cells wide and 48 tall.
   Narrative scenes are not attempted. A scene of several figures in a
   medallion 30 cells across would give each figure a head of two cells,
   which reads as a dot.
5. **Lead.** Every boundary between two colour regions is a lead, as in
   real glass, where no two pieces touch without one. The lead is the
   one-cell band on the inner side of each region's edge, the rug's
   outline tone. Regions larger than the density allows are then cut into
   pieces by extra leads: the border into lengths, a plain ground by the
   cobblestone layout (`Masonry` in [pattern.rs](../../core/src/pattern.rs),
   whose mortar becomes lead), a figure's robe by long folds following the
   figure's height. A piece narrower than 2 cells is joined to its
   neighbour, so every piece shows colour between its leads.
6. **Iron.** Saddle bars cross each light at panel joints, spaced so the
   panels are about as tall as the light is wide, closer as density rises;
   a lead runs under each bar. A light wider than 24 cells gets a stanchion
   up its middle. In the Medallions programme the armature follows the
   medallions' outlines (the ring band). Bars end in the stone.
7. **Layers through the depth.** Along y, from the outside:
   - depth 1: one layer: glass and lead; iron is drawn as lead.
   - depth 2: glass and lead outside; iron inside, only where the bars are.
   - depth 3 or more: stone through the whole depth; the glass layer is one
     cell in from the outside face, so stone frames it on both faces; the
     iron is the next layer in; the cells inside the iron are air except the
     stone.

   Lead is flush with the glass. Real came stands out of the glass by about
   a millimetre each side; a cell of relief would make every lead look like
   a bar. Seen from inside, the bars lie on the glass; seen from outside,
   they show through it as dark lines.
8. **Tiles to bricks.** Each layer is cut into tiles by the four-sample rule
   of the patterns (`tile_at`): a tile is one part, or two parts split on a
   diagonal, which is how the quarries and the 45-degree parts of the
   tracery are exact. Tiles of one part and colour are joined into the
   largest bricks (`joined`, as a picture's are), and a split tile is two
   ramps that fill its box between them. Stone tiles of the same column
   through all layers are joined through the depth.
9. **Measured.** The window's distance function is the outline pushed
   through the depth less the air of step 7; patterns and the glazing only
   colour it. It is laid out and measured afterwards, as a pyramid is.

How a design is chosen per seed: the same seed gives the same kind, lights,
style, programme and palette order at any size, so a window can be resized
and stay recognisably the same window. What the seed picks is drawn in a
fixed order from `Numbers`, and a choice the size cannot hold falls to the
next simpler one without moving the later draws.

### 4.4 Existing modules to reuse

| Module | What is reused |
|---|---|
| [curves.rs](../../core/src/curves.rs) | the Conic and Pointed conic heads of part 3; `flatten` |
| [fit_planar.rs](../../core/src/fit_planar.rs) | `fit_planar`: the outline and its sloped head |
| [pattern.rs](../../core/src/pattern.rs) | `tile_at`, `joined`, `Numbers`, `colour_of`; `Masonry` (cobbles) for leading a ground; `rug_garden`'s `bloom` and band outlines; the medallions' folding for grisaille |
| [furniture/pictures.rs](../../core/src/furniture/pictures.rs) | the picture's route: drawn by rule a cell to a pixel, joined into bricks; its rule of exact arithmetic for shapes |
| [sdf.rs](../../core/src/sdf.rs) | `Stroke`, `Fill`, `Field::Plate`, `Field::Without` |
| [brz.rs](../../editor/src/brz.rs) | `Stuff`, `brick_for`, `furniture_stuff` as the pattern for `window_stuff` |
| [paint.rs](../../editor/src/paint.rs) | `palettes`, `furniture_palette_names` as the pattern for the window's colour sets |

### 4.5 How detail scales with size

$`W`$ is the window's width in cells (a Rose's diameter).

| $`W`$ | Lancet | Tracery | Perpendicular | Rose |
|---|---|---|---|---|
| under 6 | one pane of one colour, no lead, no frame | same | same | a disc of one colour |
| 6 to 11 | frame; quarries or a border round one colour | as Lancet | as Lancet | frame and one colour inside, quarries from 8 |
| 12 to 23 | border, ground, rosettes; one saddle bar per panel | 2 lights and an oculus in a stone plate (plate tracery) | 2 lights, one transom | an oculus with a quatrefoil |
| 24 to 47 | medallions in an armature; a figure from 16 wide and 48 tall | 2 or 3 lights, Y or intersecting bars | 3 lights, transoms, small cusped heads | 8 spokes round a centre oculus |
| 48 to 95 | figure and canopy; stanchion | 3 or 4 lights; geometrical circles with foils | 4 or 5 lights; panel tracery in the head | 12 lights and an outer ring of 24 foiled circles |
| 96 and over | as above, with folds and diaper finer | 5 to 7 lights in pairs under sub-arches; flowing tracery | supermullions in the head; two transoms | three rings |

Leads: the density slider sets the largest piece from 12 cells across (0)
to 3 (100). A window 100 cells by 200 with quarries every 4 cells has
about 10,000 diagonal lead cells, each two bricks, which with the glass is
some 25,000 bricks: a rug's count.

### 4.6 Test plan

1. **Glass is glass.** Every brick numbered 3 to 10 is written with
   material `GLASS`, intensity `GLASS_INTENSITY` and its collision on; lead,
   iron and stone are plastic.
2. **Leads are one cell.** Every lead cell has glass on two opposite sides
   or is at a junction; no 2 by 2 square is all lead except where three or
   more pieces meet.
3. **No bare joins.** No glass cell of one colour touches a glass cell of
   another colour across a face; between pieces there is always lead or
   iron.
4. **Piece sizes.** Every glass piece is at least 2 cells across, and none
   is larger than the density's largest piece.
5. **Small is plain.** A window under 6 wide is one glass colour, no lead,
   no iron.
6. **Complexity grows.** For a fixed seed and kind, the number of glass
   pieces rises at each step of the widths 8, 16, 32, 64, 128.
7. **Density.** Raising the density from 0 to 100 never lowers the count of
   lead cells.
8. **Kinds differ.** A Rose's stone is its own image under a turn of
   $`360/n`$ degrees, to within the tiles a rotation cannot match; a
   Perpendicular window of $`n`$ lights has $`n - 1`$ stone runs from sill
   to head; a Lancet has one light. Lancet, Tracery and Perpendicular at
   width 64 with one seed differ in at least 20% of their stone cells.
9. **Symmetry.** A window with a symmetric head and Grisaille or Quarries
   glazing is its own mirror image across its middle, part for part.
10. **Layers.** With depth 4, glass is only in the second layer from the
    outside, iron only in the third, and stone in every layer.
11. **Bounds.** No brick lies outside the outline pushed through the depth.
12. **Seeds.** One seed builds the same bricks on one thread and on all;
    two seeds give windows that differ in at least 10% of their glass tiles.
13. **Timing.** A window 128 by 256 by 4 deep builds in under 300 ms in
    release.
14. **Saves.** `spec_text` then `parse_spec` returns the same window.

### 4.7 Open questions

1. `GLASS_INTENSITY`: which value looks like stained glass in the game, and
   is a higher value more see-through?
2. Should the stone bars be chamfered on both faces where they are 3 cells
   or more wide and the window 4 or more deep? It costs a chamfer pass like
   the pipe's.
3. Should a figure's face carry painted features (eyes, a nose in lead or a
   darker glass), or stay one pale piece? Painted detail is how medieval
   glass draws faces; in bricks it would be single cells.
4. Is a Gothic window the only window, or should the form also make the
   plain leaded and coloured sash windows a Victorian house has? Those
   would be Quarries and Plain glazing in a square-headed outline, which
   the Conic head cannot make (a flat head is the limit of zero rise).
5. Should glass let a player through (as water does) or stop them (as
   proposed)?
