# Victorian mansion: background research and interview questions

This blueprint gathers the background for the Victorian mansion (phase 10)
and the questions to put to the user before anything is designed. Section
7 proposes how each part of the house is generated and joined to the
others; it is a proposal for the user to settle, not a design. The user decided that the mansion replaces
the old rule-program buildings, that it is one style, and that it comes
after the furniture, pillars, stained glass and lamps; none of that is
reopened here.

All lengths are in cells. A cell is one microbrick, and a stud-sized 1x1
brick is 5 by 5 cells and 6 tall (a brick's half-extent in the file is its
size in cells: `brick_for` in [brz.rs](../../editor/src/brz.rs), and
[furniture.md](furniture.md) Part 1). Real measurements are turned into
cells at two scales, which section 3 explains: figure scale, about 6 cm to
a cell, at which a house fits the player; and furniture scale, 4 cm to a
cell, at which today's furniture is built. One foot is 5.1 cells at figure
scale and 7.6 at furniture scale.

| Section | What it gives |
|---|---|
| [1. Research summary](#1-research-summary) | the substyles, their features and where on a house each occurs, proportions, materials and colour, and which substyles stay distinct in bricks |
| [2. Interiors](#2-interiors) | the rooms of a mansion, their sizes and floors, and what furnished each one |
| [3. Scale in Brickadia](#3-scale-in-brickadia) | the player's size, the two candidate scales, the parts the mansion would reuse, brick counts, limits, and what went wrong with the old buildings |
| [4. Approaches](#4-approaches-briefly) | the families of generation technique, without a choice |
| [5. Interview questions](#5-interview-questions) | 34 questions in eight groups |
| [6. Dependencies and open risks](#6-dependencies-and-open-risks) | what must exist first and what could go wrong |
| [7. Integration strategy](#7-integration-strategy-part-by-part) | for each of seven parts (plan, proportions, levels and stairs, windows and doors, plants, porch, roof), how it is made, what it takes and what it hands on; four questions |

The main findings, before the detail:

- The four substyles the brief names (Queen Anne, Gothic Revival,
  Italianate, Second Empire) differ in their outline, which survives in
  bricks at any size: roof pitch and shape, tower shape, eaves. Five
  others come out as options of these four (Stick, Shingle, Free Classic,
  Italian villa, High Victorian Gothic), and three are not mansion styles
  (Folk Victorian, Octagon, Chateauesque). Romanesque Revival and the
  British Queen Anne are distinct and are offered as extras.
- A study of real Queen Anne houses found that plan type and style vary
  independently, so the floor plan and the style can be chosen apart
  ([Flemming 1987](https://doi.org/10.1068/b140323)).
- No public source found gives the player's height. The code assumes
  about 30 cells. The choice of scale depends on it, so it should be
  measured in the game first.
- At figure scale today's furniture is too large by half and would have
  to shrink to two thirds, losing its finer parts; at furniture scale the
  house is one and a half times the player's size.
- A furnished mansion comes to roughly 10,000 bricks plain and 150,000 to
  300,000 with patterned walls, floors and wallpaper. The game's prefab
  and light limits are server settings whose default values are not
  published.

---

## 1. Research summary

### 1.1 The period and the sources

"Victorian" names the reign of Queen Victoria, 1837 to 1901, and in
America the houses built over the same years. Styles spread through
pattern books. Andrew Jackson Downing's books of the 1840s and 1850s
promoted both the Gothic Revival and the Italianate in America, as the
Pennsylvania state historic preservation office's field guide records for
each style ([PHMC, Gothic Revival](https://www.phmc.state.pa.us/portal/communities/architecture/Styles/gothic-revival.html);
[PHMC, Italianate](https://www.phmc.state.pa.us/portal/communities/architecture/Styles/italianate.html)).

One finding from those pattern books matters more than any single
feature. Ulrich Flemming surveyed the Queen Anne houses of Pittsburgh's
Shadyside district and found "the same plan type underlying houses of
different styles", and different plan types within one style; pattern
books from Downing on showed one plan in several styles. He therefore
wrote one grammar for the plan and a separate one for its articulation in
a style ([Flemming 1987, §2.1](https://doi.org/10.1068/b140323);
[full text](https://www.andrew.cmu.edu/user/ramesh/teaching/course/48-747/subFrames/readings/Flemming-1987-EPB14_323-350.MoreThanTheSumOfParts-theGrammarOfQueenAnneHouses.pdf)).
For a generator this means the rooms can be laid out once and the style
applied afterwards, so offering several substyles need not multiply the
planning code.

The sources used, and what each is used for:

| Source | Used for |
|---|---|
| Pennsylvania Historical and Museum Commission, *Pennsylvania Architectural Field Guide* (archived 2015; [index of styles](https://www.phmc.state.pa.us/Portal/Communities/Architecture/styles/categories.html)) | each American style's identifying features and dates |
| V. S. McAlester, *A Field Guide to American Houses*, 2nd ed., Knopf, 2013 (ISBN 978-1-4000-4359-0) | subtypes of each style, through the summary by Les Crocker ([La Crosse Public Library](https://archives.lacrosselibrary.org/blog/architectural-styles-and-revivals-the-queen-anne-style/)); the book itself was not read for this blueprint |
| U. Flemming, "More than the sum of parts: the grammar of Queen Anne houses", *Environment and Planning B* 14 (1987) 323 to 350 | plan types, how rooms gather round the hall, how porches, bays and towers are added |
| A. J. Downing, *The Architecture of Country Houses*, 1850 ([archive.org](https://archive.org/details/architecturecou00downgoog)) | storey heights, bay windows, eaves and verandas in American villas |
| R. Kerr, *The Gentleman's House*, 2nd ed., John Murray, 1865 ([archive.org](https://archive.org/details/gentlemanshouseo00kerr)) | the rooms of an English house, their sizes by the cost of the house, stairs, how a dining room is furnished |
| C. L. Eastlake, *Hints on Household Taste*, 2nd ed., 1869 ([scan hosted by Washington DAHP](https://dahp.wa.gov/sites/default/files/HintsOnHouseholdTaste_Eastlake.pdf)) | floors, wall linings, curtains |
| J. Fiske, *Painting Your Historic House*, for the Ipswich Historical Commission ([Historic Ipswich](https://historicipswich.net/colors/)) | exterior colour schemes by style |
| Victorian Web, English Heritage | the British Queen Anne, polychrome brick, Osborne, Brodsworth |

### 1.2 Queen Anne

The PHMC dates the style 1880 to 1900 in its index and 1880 to 1910 on its
own page. Its list of features
([PHMC, Queen Anne](https://www.phmc.state.pa.us/portal/communities/architecture/Styles/queen-anne.html)),
with where each occurs:

| Feature | Where on the house |
|---|---|
| Steep, irregular roof with cross gables or large dormers | the whole roof; gables face front and side |
| Asymmetrical front | the street face |
| Large porch, partial or full width, with decorative wood trim, on columns or turned posts | ground floor, front, often wrapping round a corner |
| Round or polygonal corner tower with a conical roof | a front corner, rising above the eaves |
| Spindlework | the porch frieze and the gable trim |
| Projecting bay windows | ground and upper floors, front and sides |
| Textured walls: shingles, half-timbering, patterned masonry | changing from storey to storey |
| Single-pane windows, some with small decorative panes or stained glass | every floor; the small panes usually in the upper sash only (general) |

Flemming quotes a fuller description: the ground floor "may be stone
trimmed with brick, or brick trimmed with stone; the second story is
faced with clapboards or shingles; the third story often features
half-timbered gables, topped by a roof of varycolored slate", with
oriels, balconies, turrets and "clustered brick chimneys" (Maas 1972,
quoted in Flemming 1987, §1.1). His own example has gables and chimneys
"treated with particular care": stickwork patterns in the gables against
plain brick walls, chimneys "richly decorated with corbels, ribs, and
inlaid patterns". His grammar adds dormers to every roof, then towers or
turrets, bays that "may end in polygons or curves and change their shape
from floor to floor", and a porch that grows round the irregular mass,
keeping a straight open front while its back follows every break in the
wall (§3.3, figure 21).

McAlester sorts the style two ways (as summarised by Crocker, above). By
decoration: spindlework, free classic (classical columns in place of
turned posts on the porch), half-timbered, and patterned masonry. By
shape: a hipped roof with lower cross gables, a cross-gabled roof, a
front-gabled roof, and a full-width front gable. The Pennsylvania office
adds that the free classic variant "became especially popular after
1890" ([PA SHPO blog](https://pahistoricpreservation.com/hail-the-queen/)).

### 1.3 Gothic Revival

Dated 1830 to 1860 by the PHMC, which lists
([PHMC, Gothic Revival](https://www.phmc.state.pa.us/portal/communities/architecture/Styles/gothic-revival.html)):

| Feature | Where on the house |
|---|---|
| Pointed arches, as ornament and as the shape of windows | windows and doors; the porch |
| Front-facing gables with incised trim (vergeboards or bargeboards) | along the gable's raking edges |
| Steeply pitched roof | the whole roof |
| Finials or cross-bracing at the gable peaks | the apex of each gable |
| Decorative crowns (gable or drip moulds) over windows and doors | the head of each opening |
| Porches with turned posts or columns | ground floor |
| Castle-like towers with parapets | high-style houses only |
| Board-and-batten siding | Carpenter Gothic, the wooden variant |

Among Downing's designs are walls "covered with vertical plank, battened"
and roofs of "large cedar shingles in diagonal patterns" (Downing 1850,
villa designs). In Britain
the Gothic Revival brought structural polychromy: William Butterfield's
All Saints, Margaret Street, is red brick "banded and patterned with black
brick" ([Victorian Web, Butterfield](https://victorianweb.org/victorian/art/architecture/butterfield/2.html)).
The PHMC treats High Victorian Gothic (1860 to 1890) as a style of its
own.

### 1.4 Italianate and the Italian villa

Dated 1840 to 1885. The PHMC calls the villa's square tower "topped with a
bracketed cornice" its "most outstanding feature", describes villas with
"irregular massing, L- or T-shaped plans", and lists for the style
([PHMC, Italianate](https://www.phmc.state.pa.us/portal/communities/architecture/Styles/italianate.html)):

| Feature | Where on the house |
|---|---|
| Cornice with decorative brackets, under widely overhanging eaves | the whole eaves line, brackets often paired |
| Low-pitched roof | hipped, over a near-square block |
| Two or three storeys | |
| Tall, narrow windows with segmental or round heads | every floor, shorter upstairs |
| Elaborate window crowns: arched, bracketed or pedimented | over each window |
| Single-storey porch, full width or an entry portico | ground floor, front |
| Cupola, or a square tower with a bracketed cornice | the centre of the roof (cupola) or one corner (villa) |
| Quoins | the corners of the walls |

Downing's villa designs have a first storey 12 to 14 feet high and a
chamber storey of 9 to 11, roofs projecting 3 feet or more, and bay
windows of 8 to 10 feet in the opening (Downing 1850); the figures are for
his villas in general, not the Italianate ones alone. In England,
Osborne House (1845 to 1851) is the royal Italianate villa, designed with
Prince Albert's involvement and built by Thomas Cubitt
([English Heritage, Osborne](https://www.english-heritage.org.uk/visit/places/osborne/history-and-stories/osborne-style)),
and Brodsworth Hall (completed in the 1860s) is "built in soft local
magnesian limestone in the Italianate style" on "a simple T-shaped plan",
its servants' wing "lower and plainer, with a hipped roof"
([English Heritage, Brodsworth](https://www.english-heritage.org.uk/visit/places/brodsworth-hall-and-gardens/history/description/)).

### 1.5 Second Empire

Dated 1860 to 1900 (the 1860s and 1870s at its height). "The mansard roof
is the key identifying feature of this style", valued because it made the
attic usable
([PHMC, Second Empire](https://www.phmc.state.pa.us/portal/communities/architecture/Styles/second-empire.html)):

| Feature | Where on the house |
|---|---|
| Mansard roof, often of patterned shingle | the top storey: a steep lower slope and a near-flat top |
| Iron roof cresting | along the curb where the two slopes meet, and on tower roofs |
| Decorative window surrounds and dormers | dormers in the steep slope; surrounds on every window |
| Eaves with brackets | under the curb |
| One-storey porch | ground floor |
| Tower | often central, with its own mansard |
| Quoins, balustrades | corners; porch and roof edges |

Below its roof a Second Empire house carries most of the Italianate list:
brackets, tall windows with surrounds, quoins, a one-storey porch.

### 1.6 Other styles weighed

| Style | Features (PHMC unless stated) | Relation to the four |
|---|---|---|
| Stick (1860 to 1890) | steep gables, cross gables, decorative trusses at the gable peak, exposed rafters, clapboard with "horizontal, vertical or diagonal" stickwork, porches with diagonal or curved braces, towers ([PHMC, Stick](https://www.phmc.state.pa.us/portal/communities/architecture/Styles/stick.html)) | the PHMC calls it transitional between Gothic Revival and Queen Anne |
| Shingle (1880 to 1900) | shingled walls and roof, "a rather monochrome appearance since the shingles are unpainted", asymmetrical front, moderate pitches, wide porches wrapping the house, small many-paned windows, shingled round or polygonal towers ([PHMC, Shingle](https://www.phmc.state.pa.us/portal/communities/architecture/Styles/shingle.html)) | the PHMC says it resembles Queen Anne with fewer decorative details |
| Romanesque Revival (1840 to 1900) | "pronounced round arches", "heavy, massive stone or brick construction", round towers, squat columns, polychrome stonework, decorative plaques ([PHMC, Romanesque](https://www.phmc.state.pa.us/portal/communities/architecture/Styles/romanesque-revival.html)) | masonry; shares the round tower with Queen Anne |
| Folk Victorian | McAlester's name for a plain vernacular house with spindlework or brackets applied to the porch and cornice | not a mansion form |
| Octagon (1850 to 1870), Chateauesque (1860 to 1910) | listed in the PHMC index | rare; outside the brief |
| British Queen Anne | red brick and white-painted sash windows with small panes, tile-hung walls, Dutch gables, ornate brickwork, balconies; Norman Shaw's houses and Bedford Park ([Victorian Web, Queen Anne](https://victorianweb.org/victorian/art/architecture/homes/qar.html)) | a different material language from the American Queen Anne: no wooden wraparound porch or spindlework |
| British villa and terrace | detached Italianate or Gothic villas; terraced rows | the villa is the Italianate or Gothic above; a terrace is not a detached mansion |

### 1.7 Proportions

| Quantity | Value | Source |
|---|---|---|
| Ground-floor (first-storey) height | 12 to 14 ft; 10 ft in small houses | Downing 1850, villa and cottage designs |
| Upper (chamber) storey height | 9 to 11 ft; 8 ft over a kitchen wing | Downing 1850 |
| A documented example | ceilings 12 ft and 10 ft, windows 10 ft and 8 ft tall | Italianate house in Ripon, Wisconsin, 1857 to 1861 ([National Trust](https://savingplaces.org/stories/an-italianate-house-in-ripon-wisconsin-was-made-to-last)) |
| Stair | riser 7 in with tread 11 in as the standard; a lower riser needs a wider tread; width 3 to 6 ft | Kerr 1865, the chapter on staircases |
| Eaves projection | 3 ft to 3 ft 9 in | Downing 1850 |
| Bay window | 8 to 10 ft in the opening, 5 ft deep | Downing 1850 |
| Veranda | 10 to 12 ft wide (a southern house) | Downing 1850 |
| Roof pitch | steep (Gothic Revival, Queen Anne, Stick); moderate (Shingle); low (Italianate); a mansard's lower slope nearly upright | PHMC style pages; none gives a number |
| Door and window widths | about 3 ft for a door or a window light | an estimate; none of the sources above gives one |

The sources give pitch only in words. In bricks the choice is between
whole-number slopes, because the fitter lays a roof at a whole-number
slope as long ramps ([README](../../README.md), meshes from files): rise
over run of 2 to 1, 1 to 1, 1 to 2 and so on. Steep could be 1 to 1 or
steeper, low 1 to 2 or lower, a mansard's lower slope 3 or 4 to 1. That
mapping is a proposal for the interview, not a finding.

### 1.8 Materials and colour

Fiske's guide for the Ipswich Historical Commission gives the period
schemes ([Historic Ipswich](https://historicipswich.net/colors/)):

| Period | Body | Trim | Sash, doors, shutters |
|---|---|---|---|
| Early Victorian, 1840 to 1870 (Gothic Revival, Italianate) | "traditional stone- and earth colors" | "never white"; a darker shade of the body, or the reverse | often as the trim |
| Second Empire, 1855 to 1885 | two shades of one colour | the lighter of the two, usually | "black or very dark green" |
| Stick, 1860 to 1890 | flat trim boards in "vibrant, contrasting colors", such as yellow with dark green | | dark brown, deep red or maroon, with dark green or black |
| Queen Anne, 1880 to 1915 | "one or two strong colors", often one for clapboard and another for shingle | one colour unifying the body colours, plus an accent | "the darkest color on the house" |

A commercial source adds that synthetic pigments in the 1880s made
"vivid blues, greens, purples, and yellows" available, and that Queen
Anne houses were often painted in horizontal bands that change with the
siding ([This Old House](https://www.thisoldhouse.com/painting/paint-color-ideas-for-ornate-victorian-houses)).
The bright "painted ladies" of San Francisco are a later revival: the
colourist movement began in 1963, and the name dates from a 1978 book
([Wikipedia, Painted ladies](https://en.wikipedia.org/wiki/Painted_ladies)).
A painted-lady palette is therefore a modern reading of these houses, not
a period one.

In Britain the typical materials were red brick with stone or white-painted
dressings, tile hanging and rubbed or moulded brick (Queen Anne), banded
red, black and cream brick (High Victorian Gothic), and pale stone for
Italianate houses (Brodsworth's limestone).

In the game, every material is a colour on plastic except where the
exporter writes another material: glass for windows (the cathedral
window's plan, [architecture.md](architecture.md) Part 4), metal for iron
cresting and brass, and a glowing brick with a light for lamps
(`furniture_stuff` in [brz.rs](../../editor/src/brz.rs)). A form may hold
32 colours (`MOST_COLOURS` in [paint.rs](../../editor/src/paint.rs)).

### 1.9 What survives at brick scale

Feature by feature, at the two scales of section 3. Sizes marked "est."
are estimates of common practice; the rest come from the sources above.

| Feature | Real size | Cells, figure scale (6 cm) | Cells, furniture scale (4 cm) | Reads in bricks? |
|---|---|---|---|---|
| Storey, ground floor | 12 to 14 ft | 61 to 71 | 91 to 107 | yes |
| Storey, upper | 9 to 11 ft | 46 to 56 | 69 to 84 | yes |
| Eaves overhang (Italianate) | 3 ft to 3 ft 9 in | 15 to 19 | 23 to 29 | yes: the strongest Italianate mark |
| Eaves bracket | 8 in wide, 18 in deep (est.) | 3 by 8 | 5 by 14 | yes, as a stepped or wedged scroll |
| Bay window opening | 8 to 10 ft by 5 ft deep | 41 to 51 by 25 | 61 to 76 by 38 | yes; a canted bay at 45 degrees is exact in corner wedges |
| Corner turret | 8 to 12 ft across (est.) | 41 to 61 | 61 to 91 | yes; round needs the curve fitter |
| Porch post, turned | 5 to 6 in square (est.) | 2 to 3 | 3 to 4 | as a post; the turned profile only as a ring a cell proud |
| Spindle | 1.5 to 2 in (est.) | under 1 | 1 | as a row of 1-cell posts; no turning |
| Bargeboard, pierced | 12 in deep (est.) | 5 | 8 | marginal at 6 cm: a few 1-cell holes along a sloped edge; readable at 4 cm |
| Board and batten | battens 2 to 3 in at 12 in centres (est.) | battens 1 cell proud every 5 | 1 to 2 cells every 8 | yes |
| Clapboard | 4 in to the weather (est.) | 2-cell courses | 3-cell courses | yes, as ramp courses; one long brick per course per run of wall |
| Fish-scale shingles | 6 in wide (est.) | 2 to 3 | 4 to 5 | as colour pattern or staggered rows; the rounded butt needs 4 cells or more |
| Stickwork, half-timbering | boards 4 to 6 in (est.) | 1 to 2 | 2 to 3 | yes, as bands of a contrasting colour; the two look alike |
| Glazing bars | about 1 in (est.) | under 1, shown as 1 | 1 | only as 1-cell bars, two to three times too thick; small panes of the Queen Anne upper sash read as a checker |
| Iron cresting | 18 in tall (est.) | 8 | 11 | yes, as a comb of 1-cell bars with points |
| Finial | 3 ft (est.) | 15 | 23 | yes |
| Quoins | 12 by 24 in blocks (est.) | 5 by 10 | 8 by 15 | yes, as colour and a cell of relief |
| Window hood or crown | projects about 3 in (est.) | 1 | 2 | yes |
| Dentils, carved leaves | 2 in (est.) | under 1 | 1 | no |

### 1.10 Which substyles stay distinct

| Substyle | What tells it apart in bricks | Recommendation |
|---|---|---|
| Queen Anne (spindlework) | asymmetric mass, steep hipped roof with cross gables, round or polygonal corner turret with a cone, wraparound porch, bays, a different wall texture each storey | keep |
| Free Classic Queen Anne | the same mass; Tuscan porch columns in place of turned posts | a porch option of Queen Anne, not a style |
| Half-timbered and patterned-masonry Queen Anne | the same mass; wall texture only | wall-treatment options of Queen Anne |
| Stick | steep gables with trusses and stickwork bands; at brick scale the bands are the half-timbered Queen Anne's bands | fold into Queen Anne as a "stickwork" wall treatment with a gable truss; drop as a style |
| Shingle | Queen Anne mass, one colour of shingle all over, little ornament | a palette and ornament level of Queen Anne; drop as a style |
| Gothic Revival | steep front gables (1 to 1 or steeper) with bargeboards and finials, pointed windows, drip moulds, board and batten or stone | keep |
| High Victorian Gothic | Gothic Revival with banded polychrome brick | a palette and wall pattern of Gothic Revival |
| Italianate | near-square block, low hipped roof, deep bracketed eaves, cupola, tall round- or segment-headed windows with hoods, quoins | keep |
| Italian villa | Italianate with an asymmetric square tower and an L or T plan | a tower and plan option of Italianate |
| Second Empire | the Italianate body under a mansard roof with dormers and cresting, often a central mansard tower | keep: the mansard outline is unlike any other; most of its code is the Italianate's |
| Romanesque Revival | masonry with broad round arches at the entrance, squat columns, round towers, rough stone | distinct (rough stone could use the cobblestone texture); mostly public buildings, so an extra |
| British Queen Anne | red brick, tile hanging, white small-paned sashes, Dutch gables, no wooden porch | distinct from the American Queen Anne by material; an extra if Britain is wanted |
| Folk Victorian, Octagon, Chateauesque | | drop: not a mansion, or rare |

Two of the four requested styles share most of their parts: Second Empire
is the Italianate body with another roof. The other pairs that come out
the same in bricks are listed above, each with the reason.

---

## 2. Interiors

### 2.1 The rooms of a mansion

Kerr sets out the rooms a house of a given cost should have, and their
sizes. For a house of £5,000 in London he lists 30 family rooms and 29
offices, which he then trims and sizes (Kerr 1865, Part V, chapter VII):

| Room | Kerr's size, feet | Cells, figure scale | Cells, furniture scale |
|---|---|---|---|
| Dining room | 24 by 17 | 122 by 86 | 183 by 130 |
| Drawing room | 24 by 17 | 122 by 86 | 183 by 130 |
| Library | 14 by 14 | 71 by 71 | 107 by 107 |
| Morning room | 14 by 14 | 71 by 71 | 107 by 107 |
| Gentleman's room or study | 12 by 10 | 61 by 51 | 91 by 76 |
| Cloakroom and WC | 10 by 10 | 51 by 51 | 76 by 76 |
| Porch | 8 by 8 | 41 by 41 | 61 by 61 |
| Hall | 14 by 12 | 71 by 61 | 107 by 91 |
| Staircase (each of three floors) | 12 by 12 | 61 by 61 | 91 by 91 |
| Bedrooms: 3 large, 6 ordinary | 16 by 14; 14 by 14 | 81 by 71; 71 by 71 | 122 by 107; 107 by 107 |
| Dressing rooms (3) | 10 by 10 | 51 by 51 | 76 by 76 |
| Nurseries (2) | 14 by 14 | 71 by 71 | 107 by 107 |
| Bath and WC (2) | 10 by 10 | 51 by 51 | 76 by 76 |
| Offices | kitchen, scullery, larders, store room, wash-house, laundry, linen room, butler's pantry, service room, housekeeper's room, servants' hall, cellars for wine, beer and coal, four servants' bedrooms, a box room | | |

The family rooms total 6,310 square feet with walls and the offices 3,900.
In his house of £20,000 the dining room is 30 by 20 ft, the drawing room
40 by 20, the library 22 by 16, and there are a billiard room of 24 by 16,
a conservatory of 24 by 12, a kitchen of 20 by 18 and a scullery of 16 by
14 (Kerr 1865, Part V, chapter IX). On bedrooms Kerr writes that "a square of 16 feet
makes a good ordinary room", 18 by 24 "a room of the first class", and
rooms under about 14 by 12 "ought scarcely to be proposed in a house of
respectable pretensions".

An American middle-class Queen Anne house had fewer rooms. Flemming's
example, built in Pittsburgh in 1887, has an entrance hall and main stair
at right angles, a parlour, a "library" used for naps, board games and
family gatherings, a dining room and a kitchen on the ground floor;
bedrooms above, with a day nursery over the kitchen and a bathroom at the
back reached by a secondary corridor beside the service stair; and the
servants' bedrooms in the attic (Flemming 1987, §1.1).

### 2.2 How the rooms are arranged

Flemming sorts the plans of his sample into four types by where the
entrance hall is (§2.1):

| Plan type | Arrangement |
|---|---|
| Side hall | one and a half bays wide: a long, narrow hall down one side, parlour, dining room and kitchen in a row beside it; for narrow lots |
| Corner hall | two bays wide: the hall with its stair takes one front corner and is a public room, "almost always" with a fireplace; one room in each of the four corners ("four-corner house") |
| Centre hall | two and a half bays: hall and stair in the middle half bay, rooms on both sides front to back |
| Corner room | a centre entrance, with entrance and stair halls at an angle enclosing a room in the corner |

Two rules held across his sample: "the parlor always faces the front, and
the kitchen is always close to the dining room", joined by a butler's
pantry where they do not touch. Otherwise the rooms take any order round
the hall, which is "both a separator (when the doors are closed) and a
connector (when the doors are thrown open; large sliding doors are
frequently used between rooms)". His grammar places the rooms round the
hall first and adds the stair later (§2.2).

The floors of a large house, from Kerr's lists and the two examples: a
basement or cellars (wine, beer, coal); the ground floor with the
reception rooms and, in a wing, the offices; the first floor with
bedrooms, dressing rooms, nurseries and bathrooms; and an attic with
servants' bedrooms and a box room. Kerr faces the drawing room
south-east; it is "the Lady's Apartment essentially",
whose character is to be "entirely ladylike", in contrast to the dining
room (Kerr 1865, the chapters on the dining room and drawing room).

### 2.3 What each room held

The table gives what the sources state; rows without a source are
ordinary period practice and are marked "general".

| Room | Furniture | Lighting | Windows | Walls, floor, fireplace |
|---|---|---|---|---|
| Entrance hall and stair | hall stand, bench or settle, chairs, a table; statues in a grand hall (Brodsworth bought Italian marble statues for its halls in 1865) | a hanging lantern (general) | a stained-glass window on the stair landing (general; the PHMC lists stained glass among Queen Anne windows) | encaustic tiles on the floor, "the best mode of treating a hall-floor"; tiles to "three or four feet" up the wall, or marble or oak panelling (Eastlake 1869, pp. 44 to 47); a fireplace in a corner-hall plan (Flemming) |
| Drawing room or parlour | sofas, easy chairs, occasional tables, a piano (general); delicate rather than massive furniture (Kerr) | a gasolier from the ceiling, lamps, candles (general; Brodsworth was lit by gas) | bay window; curtains on a rod with a valance, lace or muslin summer curtains (Eastlake) | wallpaper; marble chimneypiece and overmantel mirror (general); carpet with a parquetry border "two or three feet from the wall" (Eastlake, p. 99) |
| Dining room | dining table and chairs, a sideboard at one end "at the back of the master's chair", dinner waggon (Kerr) | gasolier over the table (general) | "a bay-window at one end, facing the sideboard at the other, with the fireplace in the middle of one side" (Kerr) | darker, heavier decoration than the drawing room (Kerr's contrast); Turkey carpet (Eastlake, p. 97, recommends "the humblest type of Turkey carpet") |
| Library or study | bookcases, a desk or writing table, armchairs | table lamp | | panelling or paper; fireplace |
| Morning room, boudoir | small sofa, chairs, writing desk | | | |
| Billiard room (large houses) | billiard table, cue racks, raised seats | lamps hung low over the table (general) | | |
| Conservatory | plants in pots, iron and glass structure | | glass walls and roof | tiled floor (general) |
| Bedrooms | bed (a four-poster or half-tester in the best rooms), wardrobe, chest of drawers, washstand, dressing table, chairs (general); bed placed on a long wall with the light at the end (Kerr) | candles, an oil lamp | one wall of windows only, "not advisable to multiply windows" (Kerr) | wallpaper; small fireplace; carpet |
| Dressing room | wardrobe, washstand, chair | candle | | |
| Nursery | small beds, table and chairs, toys, a fireguard (general) | | barred window (general) | |
| Bathroom | bath, washbasin, WC | | | tiled walls (general) |
| Kitchen | cooking range, dresser, a large table; Brodsworth's "cavernous Victorian kitchen with its impressive cooking range" | | | flagstones or tiles (general) |
| Scullery, larders, pantry | sink, copper, shelves | | | stone floor (general) |
| Servants' hall | long table, benches | | | plain finish; Brodsworth's servants' furniture was "grained" |
| Attic, servants' bedrooms | iron or plain beds, a chest, a washstand | candle | dormer windows | plain |

Eastlake records two wall treatments that change how a room reads: a
wainscot or dado about three feet high under the wallpaper, then out of
fashion and coming back, and wall linings of marble or of paper "stained
and varnished in imitation of marble" in halls (Eastlake 1869, pp. 46 and
109). Curtains at the time hung from a heavy pole with ornamental ends,
"looped up in clumsy folds" over metal hooks, under a gilt cornice, which
Eastlake criticises in favour of a plain rod behind a wooden boxing and
valance (pp. 86 and 87). Brodsworth's family rooms were furnished in 1863 by Lapworths of
London with "high-quality mahogany furniture and highly patterned carpets
and curtains" (English Heritage).

### 2.4 Rules a furniture layout could follow

Kerr gives a dining room by numbers (Kerr 1865, the chapter on the dining
room). In cells:

| Kerr's rule | Feet or inches | Figure scale | Furniture scale |
|---|---|---|---|
| Table width | 4 to 6 ft | 20 to 30 | 30 to 46 |
| Seated person, each side of the table | 20 in | 8 | 13 |
| Length of table per person | 24 to 30 in | 10 to 13 | 15 to 19 |
| Passage behind the chairs | 2 ft 6 in to 6 ft | 13 to 30 | 19 to 46 |
| Sideboard | 6 by 2 ft to 10 by 3 ft | 30 by 10 to 51 by 15 | 46 by 15 to 76 by 23 |
| Chair out from the wall | 20 in | 8 | 13 |
| Chimneypiece and fender out from the wall | 15 to 30 in | 6 to 13 | 10 to 19 |
| Least room width | 16 ft; 18 to 20 ft "a full width" | 81; 91 to 102 | 122; 137 to 152 |

Today's sideboard (44 by 12 cells) is just under the small end of Kerr's
range at furniture scale, and today's chair (11 cells wide) fits his
seat. Today's dining table is 24 cells wide, which is
about 3 ft at that scale, narrower than Kerr's 4 to 6 ft.

---

## 3. Scale in Brickadia

### 3.1 How big the player is

> **Measured on 2026-11-17.** The user measured the player in the game: 25
> cells tall (50 game units), legs 10 cells and head about 5, 16 cells wide with
> the arms, 13 cells of collision width. For an adult of 1.75 m that is
> 7 cm to a cell. Figure scale in 3.2 is then 7 cm, not 6 cm, and its
> column should be multiplied by about 0.86; today's furniture at 4 cm is
> 1.75 times life beside the player, not 1.5. A step's height and the
> steepest walkable slope are still to be measured.

No public source found states the player's height. Brickadia's blog post
on the avatar system gives no dimensions and says parts fit players "of
any size and shape" ([Brickadia, player parts](https://brickadia.com/blog/the-new-avatar-system-player-parts/));
the Alpha 5 notes give brick limits but no player size
([Brickadia, Alpha 5](https://brickadia.com/blog/alpha-5/)); the wiki
address did not resolve. Searches of the forums and of Reddit found
nothing either.

The code holds two estimates of its own. `Furniture::usual_size` says "a
figure in the game stands about thirty cells tall"
([furniture.rs](../../core/src/furniture.rs)), and the maze's
`USUAL_HEIGHT` of 30 cells is "a little over a player's own, so that the
maze cannot be seen over" ([maze.rs](../../core/src/maze.rs)). Together
they put the player at somewhere between 25 and 30 cells, which is 4 to 5
bricks of 6 cells. Confidence is low: neither comment cites a
measurement.

Three numbers decide the mansion's scale, and all three can be measured
in a few minutes in the game: the player's height (stand beside a column
marked every 2 cells); the highest step the player walks up without
jumping (a row of steps 1, 2, 3 and 4 cells high); and the steepest ramp
the player walks up (ramps of rise 1 in run 1, 2 and 3). The last two
decide whether stairs can be real steps (Kerr's 7 in riser is 3 cells at
figure scale and 4 to 5 at furniture scale) or must be ramps.

### 3.2 Two candidate scales

If the player stands 30 cells tall and stands for an adult of about
1.75 m, a cell is about 6 cm: figure scale. Today's furniture is built at
4 cm to a cell, "one and a half times life beside a figure", which leaves
"a chair's leg room to be a leg and its back room for slats"
(`Furniture::usual_size`). A house at furniture scale is therefore one and
a half times the player's size; a house at figure scale needs furniture at
two thirds of today's usual sizes.

| | Figure scale (6 cm) | Furniture scale (4 cm) |
|---|---|---|
| Ground-floor ceiling, 12 to 14 ft | 61 to 71 | 91 to 107 |
| Upper ceiling, 9 to 11 ft | 46 to 56 | 69 to 84 |
| Attic, 8 ft | 41 | 61 |
| Floor between storeys, about 1 ft (est.) | 5 | 8 |
| Door, 3 by 7 ft (est.) | 15 by 36 | 23 by 53 |
| Front door, 3.5 by 8 ft (est.) | 18 by 41 | 27 by 61 |
| Ground-floor window, 3 by 10 ft | 15 by 51 | 23 by 76 |
| Stair riser and tread, 7 and 11 in | 3 and 5 | 4 to 5 and 7 |
| Stair width, 3 to 6 ft | 15 to 30 | 23 to 46 |
| Kerr's £5,000 house, one floor of the main block (est. 58 by 58 ft) | about 295 by 295 | about 440 by 440 |
| Three storeys, roof and a tower (est. 60 to 65 ft) | about 300 to 330 tall | about 460 to 500 tall |
| Today's chair, 11 by 11 by 23 | 7 by 7 by 15 | as now |
| Today's dining table, 44 by 24 by 19 | 29 by 16 by 13 | as now |
| Today's bed, 30 by 52 by 24 | 20 by 35 by 16 | as now |

At figure scale a 30-cell player goes through a 36-cell door and has a
room of 61 cells or more over the head, and the furniture loses its
finer parts: a chair's legs and slats become single cells. At furniture
scale the furniture keeps its detail, every room is one and a half times
as tall as the player would expect, and the brick count of every surface
grows by about 2.25. A third possibility is a model not meant to be
walked into, at a fraction of figure scale, where the interior would be
little more than coloured floors and silhouettes of furniture.

### 3.3 Parts the mansion would reuse

| Part | Where it is | What it gives the mansion | Size that matters |
|---|---|---|---|
| Furniture | [furniture.rs](../../core/src/furniture.rs), [furniture/](../../core/src/furniture/); the keep list and per-kind settings in [furniture.md](furniture.md) Parts 0 and 2 | every room's contents; a kind is a function from a box to parts, laid out and not fitted, so a room of furniture builds in well under a millisecond ("laid in under a hundredth of a millisecond" each, [features.md](../features.md)) | usual sizes above; detail falls away below about two thirds of them |
| Grand chandeliers, four-poster beds, Tiffany lamp | [furniture.md](furniture.md) Parts 4 to 6 (planned) | the Gasolier design for gas-era rooms; four-posters and half-testers for principal bedrooms | the chandelier tiers by radius: 8 arms from 10 cells, two tiers from 20 |
| Curtains | the four-poster's pleated curtain, [furniture.md](furniture.md) Part 5, step 6 (planned) | window curtains: pleats as upright ramps, "a curtain 40 cells tall and 12 wide is 6 bricks" | flat below 6 cells wide |
| Pillars | [architecture.md](architecture.md) Part 1 (planned) | porch posts and portico columns | flutes from $`D = 16`$ and in full from 32; Ionic and Corinthian capitals from 12; Clustered from 12; Cushion from 8. A porch post of 2 to 4 cells is below every threshold, so only the plain Pier and a plain Tuscan apply; the orders appear only on porticos with columns 12 cells across or more |
| Three-point arch | [architecture.md](architecture.md) Part 3 (planned) | round, segmental and pointed window heads, porch and entrance arches | |
| Cathedral window | [architecture.md](architecture.md) Part 4 (planned) | stained glass at the stair landing and in Queen Anne upper sashes; Gothic lancets | a window 6 to 11 wide is a frame and quarries round one colour; 12 to 23, a border, ground and rosettes; medallions from 24. A domestic window at figure scale (15 cells) is in the second tier. The form has no square head (its open question 4) |
| Paintings and portraits | [pictures-and-statue.md](pictures-and-statue.md) Parts 1 and 2 (planned) | pictures on every wall | a 2 by 3 ft painting is 10 by 15 cells at figure scale: horizon and silhouettes only; recognisable buildings and doors from 28 cells on the shorter side |
| Statue | [pictures-and-statue.md](pictures-and-statue.md) Part 3 (planned) | hall statues, garden figures | a face from 45 cells tall |
| Rug | `Drawn::Rug`, `rug_garden` in [pattern.rs](../../core/src/pattern.rs); [algorithm.md](../algorithm.md), "The rug" | Turkey carpets in the principal rooms | the full rug from 48 tiles on its shorter side; a 12 by 9 ft carpet is 61 by 46 at figure scale (the small-rug rules) and 91 by 69 at furniture scale (the full rug) |
| Wall textures | the brick, plank and cobblestone patterns in [pattern.rs](../../core/src/pattern.rs) | brick walls, floorboards, rough stone | patterns go on flat faces and a box's sides only and never reshape a form |
| Lamps | `MOST_LIGHTS` (8 per piece) in [lights.rs](../../core/src/furniture/lights.rs); written as `Component_PointLight` in [brz.rs](../../editor/src/brz.rs) | lit rooms | see 3.5 |
| Plants | Plant form, Potted category ([plants.md](plants.md) Part 4, planned) | conservatory, window boxes, garden | |
| Landscape | Landscape form ([plants.md](plants.md) Part 5, planned) | the lawn round the house | |

### 3.4 Size and brick count of a furnished mansion

Nothing here was measured on a house. The figures multiply densities
measured on other forms by areas of an assumed house: figure scale, a main
block about 300 by 240 cells and 330 tall, three storeys and an attic,
about 25 rooms, 70 windows and 40 doors. The densities are a rug 240 by
160 at "some twenty thousand bricks", about one brick to two cells of
floor ([algorithm.md](../algorithm.md)); a cathedral window 100 by 200
with quarries every 4 cells at "some 25,000 bricks"
([architecture.md](architecture.md) 4.5); and a dining table of 8 to 37
bricks, a chair of 9 to 16 ([features.md](../features.md)).

| Part | Plain | Detailed |
|---|---|---|
| Walls, floors and ceilings, cut round openings | 1,500 | 1,500 |
| Outer wall texture (about 170,000 square cells of wall) | none | 5,000 as clapboard courses; about 40,000 as brick bond |
| Windows and doors | 1,100 (frame, sashes, sill, hood) | 3,600 (glazing bars, panelled doors) |
| Stained glass (stair, upper sashes, front door) | none | 2,000 to 5,000 |
| Roof, dormers, tower roof | 500 | 2,500 to 10,000 with patterned slate or shingle bands |
| Ornament: brackets, spindles, cresting, bargeboards, finials, chimneys, porch | 300 | 2,000 to 4,000 |
| Furniture, 8 to 15 pieces a room | 5,000 | 10,000 to 20,000 (bookcases with books, chandeliers with drops, four-posters) |
| Pictures, about 40 | 4,000 | 4,000 to 40,000 |
| Carpets as rugs, 10 principal rooms | none | about 14,000 |
| Wallpaper and dado, 25 rooms | none | 60,000 to 160,000 |
| Total | about 10,000 to 12,000 | about 150,000 to 300,000 |

At furniture scale the textured surfaces grow by about 2.25 and the
detailed total would approach 300,000 to 600,000. The old rule-program
buildings were 557 to 1,257 bricks (3.6). The editor already draws a
lawn of 335,000 bricks ([performance.md](../performance.md)), and the
prefab-paste plan treats 100,000 bricks as one tile set that pastes "in
well under a second" ([furniture.md](furniture.md) 7.5).

Time: furniture is laid out with no fitting, so the furnished interior
should cost milliseconds. Parts that are fitted cost more: round turrets
and curved mansards through the curve fitters, statues through
`fit_volume` (the statue plan's target is under 1 s for a figure 120
tall). Patterns are laid at single microbricks whatever the brick budget
(`build` in [spec.rs](../../core/src/spec.rs)), so wallpaper and carpets
cost bricks rather than time. None of this has been timed on a house.

### 3.5 Limits in the editor and the game

| Limit | Value | Where | What it means for the mansion |
|---|---|---|---|
| Span of a form | 1,000 cells | `MAX_SPAN` in [spec.rs](../../core/src/spec.rs) | a house of 300 to 500 cells fits; a large estate with grounds may not |
| Cells of a fitted form | 32,000,000 | `MAX_CELLS` in [spec.rs](../../core/src/spec.rs) | a whole house fitted cell by cell (440 by 440 by 500 is 97 million) would be refused; laid out as furniture is, the limit does not apply, but fitted parts (a turret) must be fitted on their own boxes |
| Colours of a form | 32 | `MOST_COLOURS` in [paint.rs](../../editor/src/paint.rs) | a house with several woods, fabrics, wallpapers, glass colours and an exterior scheme can need more than 32; one form, or a group of forms each with its own colours, is a question for the user |
| Lights per furniture piece | 8 | `MOST_LIGHTS` in [lights.rs](../../core/src/furniture/lights.rs) | 25 rooms of lamps could be 100 to 200 lights |
| Light and other components per player | a per-user quota set by the server; no default published | "a single per-user quota of active components (lights, audio, item spawns, engines, etc)" ([Brickadia, Early Access 2](https://brickadia.com/blog/early-access-2/)) | a lit mansion may exceed the quota on some servers |
| Bricks in a prefab | a server setting, "Max Prefab Bricks"; no default published | [Brickadia, Early Access 2](https://brickadia.com/blog/early-access-2/), [Alpha 5 Patch 6](https://brickadia.com/blog/brickadia-alpha-5-patch-6/) | a 300,000-brick paste may be refused on servers with a lower setting |
| Bricks in one chunk | a limit exists; its value is not published | "Fixed being able to place more bricks in a single chunk that the world serializer will allow to load" (Early Access 2) | dense wallpaper and carpets pack many bricks into a small space |
| Longest brick | unclear | `MAX_SPAN`'s comment says "a brick is at most 80 cells long"; the Alpha 5 notes give 100 studs (500 cells); the project's notes record a brick of 4,000 microbricks seen in the game | decides how many bricks a long wall, floor or clapboard course takes |
| Doors that open | a Door component driven by wires, from the developers' plan ([Brickadia, Interactive Brickadia](https://brickadia.com/blog/interactive-brickadia-next-steps)); not confirmed in the current game | the exporter writes only the point-light component today | opening doors need a new component in [brz.rs](../../editor/src/brz.rs) |

### 3.6 The old rule-program buildings, and why they fell short

ModernHouse, SeaVilla and CarmaTower were MarkovJunior programs
([MarkovJunior](https://github.com/mxgmn/MarkovJunior)) in
`core/models/markov/`. A program rewrites a grid of letters by rules, and
ModernHouse and SeaVilla call wave function collapse over tilesets
(`Partition`, `PartitionedEdges`, `MarchingHills`) to fill it. Every cell
of the finished grid was built as a cube of 1 to 20 microbricks, the
**Cell size** ([features.md](../features.md), Rule programs). The user
found them slow, unwieldy and of low quality, and the documents record
why:

| Fault | What the documents record |
|---|---|
| Few, coarse bricks | at their usual sizes ModernHouse was 557 to 697 bricks, SeaVilla 1,105 to 1,257 ([algorithm.md](../algorithm.md) 7.14). A window, a wall panel or a stair was a whole cell; nothing was smaller than the grid |
| Seeds that fail | ModernHouse's tiles could not be fitted for 9 of the seeds 1 to 30, and SeaVilla drew unusable stairs and flooded its grid for 5 of 30, running some 36,000 turns before it was given up (algorithm.md 7.14). Users saw about one seed in three and one in six fail ([features.md](../features.md)) |
| Slow | one turn of a `wfc` node took up to 3 s; opening a save ran each program again, "ten seconds for a CarmaTower" ([future-work.md](../future-work.md)); runs went on a second thread to keep the window alive |
| Unwieldy | grid, cell size, seed, finish, step limit, play, pause, step, restart and speed controls; a run as a setting; a 16-seed retry loop |
| Colours | ModernHouse's grids had 45 letters for a form's 32 colours, so the last letters shared a colour |
| Wrong subject | modern flat-roofed houses, flats and fantasy towers, unfurnished, with no interior to speak of |

What follows for the mansion: a layout that cannot fail (every seed gives
a house), no search that may run for seconds, parts sized in cells by rule
so that detail grows with size as the rug's does, and furniture inside.

---

## 4. Approaches, briefly

These are the families of technique the literature offers. None is chosen
here; the interview answers decide which fit.

**Shape grammars.** A shape grammar is a set of rules, each replacing a
shape with an arrangement of smaller shapes, applied until no rule
applies. Stiny and Gips introduced them for painting and sculpture
(*Information Processing 71*, 1972). Architects have used them to
describe a body of real buildings precisely: Koning and Eizenberg wrote
one for Frank Lloyd Wright's prairie houses
([Koning and Eizenberg 1981](https://doi.org/10.1068/b080295)), and
Flemming the two grammars for Queen Anne houses described in 1.1
([Flemming 1987](https://doi.org/10.1068/b140323)). Flemming's is the
nearest published work to this task: its rules place rooms round a hall,
grow a basic mass, add dormers, towers and bays, and grow a porch round
the result. For the user this would mean a style written as rules that
can be read and checked against the sources, one plan grammar shared by
all substyles, and choices made by the seed at each rule.

**Split grammars and CGA.** Wonka and colleagues restricted shape
grammars to rules that split a box into smaller boxes along its axes,
which makes them fast and suits façades of floors and bays
([Wonka et al. 2003](https://doi.org/10.1145/882262.882324)). Müller and
colleagues' CGA shape builds a mass model from boxes and roofs, splits
each façade into floors and tiles, and places windows and ornament in the
tiles, with occlusion tests so that a window is not put where two volumes
meet ([Müller et al. 2006](https://doi.org/10.1145/1141911.1141931)).
Later work lets rules see and coordinate with other shapes, so that
neighbouring parts agree ([Schwarz and Müller 2015](https://doi.org/10.1145/2766956)).
Splits along axes match the brick grid, and a split never leaves a gap or
an overlap; turrets, bays at 45 degrees and curved roofs sit outside the
box splits and need rules of their own. For the user it means fast
exteriors whose detail can be tied to size thresholds, and an interior
generated by a different method.

**Floor plans by subdivision.** A footprint is divided into zones
(public, private, service) and each zone into rooms. Marson and Musse use
squarified treemaps, which keep rooms close to square, then connect rooms
by corridors where a room has no door to the hall
([Marson and Musse 2010](https://doi.org/10.1155/2010/624817)). It always
produces a plan and is quick. It suits rectangular and L or T footprints
and Flemming's four plan types; it does not by itself give a tower room or
a bay, which are added afterwards.

**Floor plans by optimisation over a room graph.** A list of rooms and
which must adjoin which (a graph) is turned into a plan by searching for
positions that satisfy it. Merrell, Schkufza and Koltun learn the room
list and adjacencies from real plans with a Bayesian network, then lay
them out by stochastic optimisation and build the result in 3D
([Merrell et al. 2010](https://doi.org/10.1145/1882261.1866203)). Wu and
colleagues train a neural network on a large set of real plans
([Wu et al. 2019](https://doi.org/10.1145/3355089.3356556)). The graph
form matches how the period sources speak (parlour to the front, kitchen
next to the dining room), but optimisation may not converge for every
seed, which was the old buildings' fault, and the trained methods need a
dataset and a model, against the project's rule of Rust only with few
dependencies.

**Furniture layout.** Once a room exists, pieces are placed by rules or by
optimisation. Merrell and colleagues encode interior-design guidelines
(clearances, conversation areas, balance, alignment) and suggest layouts
interactively ([Merrell et al. 2011](https://doi.org/10.1145/1964921.1964982));
Yu and colleagues optimise placements against costs drawn from example
rooms ([Yu et al. 2011](https://doi.org/10.1145/1964921.1964981)). The
period sources supply rules of the first kind directly: Kerr's dining room
in 2.4 is a placement rule set in numbers. For the user it means each
room kind described as a short list of rules (sideboard at the end
opposite the bay, fireplace mid-side, chairs round the table), which is
deterministic and fast.

A survey of procedural world generation places these families side by
side ([Freiknecht and Effelsberg 2017](https://doi.org/10.3390/mti1040027)).
MarkovJunior's rewriting of letters on a grid, used by the old buildings,
is a grammar over cells; its coarseness came from the grid being the
smallest unit of detail.

---

## 5. Interview questions

Each question can be answered in a few words. Where there are options
they are listed, with why the answer matters.

### A. Style

1. **Substyles.** One substyle only (which?), several chosen by a
   setting, or a blend the seed mixes? One substyle is one set of rules.
   Several share the plan (1.1) and differ in their exterior rules. A
   blend risks houses mixing features that never occurred together.
2. **Which substyles,** if several: of Queen Anne, Gothic Revival,
   Italianate and Second Empire, all four? And either extra from 1.10:
   Romanesque Revival, British Queen Anne? Each extra is a set of roof,
   window and wall rules.
3. **Agree with the folding in 1.10?** Stick, Shingle, Free Classic and
   the half-timbered and patterned-masonry Queen Annes as options of Queen
   Anne; Italian villa as an option of Italianate; High Victorian Gothic
   as a palette of Gothic Revival; Folk Victorian, Octagon and
   Chateauesque dropped.
4. **America, Britain, or both?** American houses are timber with
   porches and spindlework; British ones brick, tile and stucco, without
   wraparound porches. It also decides the room names (parlour or drawing
   room) and whether a service wing is expected.
5. **Colours.** Period schemes after Fiske (earth tones, dark sash), the
   modern painted-lady polychrome, or both as palettes? Should the palette
   follow the substyle?

### B. Scale and size

6. **Walk-in or model?** Options: figure scale (about 6 cm a cell; the
   player fits; furniture at two thirds of today's size, with less
   detail); furniture scale (4 cm; furniture as today; rooms and doors one
   and a half times the player's size; about 2.25 times the bricks on
   every surface); a model not meant to be entered.
7. **Can you measure in the game** the player's height, the highest step
   walked without jumping, and the steepest ramp walked (3.1)? The scale
   and the stairs depend on them.
8. **Size range.** From what to what? For example, from a four-room
   Queen Anne like Flemming's (ground floor about 40 by 50 ft) to a house
   like Kerr's £5,000 one (30 family rooms and 29 offices). One size
   setting, or a choice of house types?
9. **Floors.** How many storeys: 2, 3, or chosen? An attic with servants'
   rooms? A basement or cellar?
10. **Footprint.** Rectangle, L, T, irregular (Queen Anne), with or
    without a tower; a fixed set to pick from, or left to the seed?

### C. Exterior

11. **Features.** Which must appear, which may, and which never: porch or
    veranda (wraparound?), tower or turret, cupola, bay windows, oriels,
    balconies, chimneys, dormers, brackets, quoins, cresting, finials,
    bargeboards, stained glass, conservatory.
12. **Wall surfaces.** Textured walls (clapboard courses, shingle
    patterns, brick bond, stone) cost 5,000 to 40,000 bricks a house
    (3.4). Wanted, optional, or plain colour only?
13. **Sash windows.** The cathedral window form has no square head. Build
    sash windows in the mansion's own code, or give the window form a
    square head (architecture.md open question 4)?
14. **Grounds.** Garden, lawn (Landscape form), fence or railings, gate,
    path, statues, outbuildings? Or the house alone?

### D. Interior

15. **Rooms.** Which room kinds (2.1, 2.3)? Must every house have the
    full set at its size, or does the seed choose? Is a service wing
    (kitchen, scullery, servants' hall) wanted, or only the family rooms?
16. **Furniture per room.** Is the table in 2.3 right as a starting list?
    It needs from the furniture keep list: bed, four-poster, cupboard (as
    a wardrobe), chest of drawers, sideboard, dining table, desk, side
    table, chair, armchair, sofa, bench, stool, bookcase, table lamp,
    floor lamp, pendant, chandelier, sconce, candlestick, painting,
    portrait, and potted plants. Kitchen cabinet and coffee table have no
    place in a Victorian room (furniture.md Part 0). Should they stay for
    other builds?
17. **New kinds.** Which of these should exist before the mansion:
    fireplace with chimneypiece and overmantel mirror, piano, washstand,
    dressing table, kitchen range, dresser, bath and WC, hall stand, long
    case clock, billiard table, mirror, folding screen? Each is a new
    furniture kind.
18. **Lighting.** Lit lamps in the game, and how many per room, given that
    servers cap active components per player (3.5)? Gas-era fittings only
    (gasolier, oil lamp, candle), or electric too?
19. **Interior detail level.** Which of: wallpaper patterns, dado or
    wainscot, cornice and picture rail, ceiling roses, floors (boards,
    parquet border, encaustic tiles, carpets as rugs), fireplaces,
    stairs with balusters and a newel. Wallpaper is the largest single
    cost (3.4). Tiered by size, or chosen?
20. **Curtains.** Pleated curtains (the four-poster's method), lace inner
    curtains, a valance or pelmet, tie-backs? Every window, or principal
    rooms only?
21. **Doors.** Doors that open with the game's door component (not yet
    written by the exporter), fixed closed doors, or open doorways only?
22. **Stairs.** Real steps or ramps (depends on question 7)? A back stair
    for servants as well as the main stair?
23. **Roof and attic.** Is the roof walkable or reachable? Is the roof
    space a usable attic, or solid?

### E. Settings and editing

24. **Panel or seed.** Which choices belong in the panel (for example
    style, size, storeys, footprint, feature ticks, palette, detail
    level), and which are left to the seed (room order, which features
    where, furniture choice)?
25. **Editable afterwards?** A one-shot build, or a form whose rooms can
    be changed later (pick a room, change its kind or re-roll its
    furniture)? The second needs rooms kept in the saved settings.
26. **One form or many.** The whole house as one form (one set of 32
    colours, one seed), or a group of forms (a shell plus separate
    furniture forms that can be moved and edited)?
27. **Seeing inside.** In the editor, should there be a way to hide the
    roof and upper floors, or cut the house open, to see the rooms?

### F. Cost

28. **Bricks.** Is there a ceiling the build must stay under (for example
    50,000, 100,000, 300,000)? Should detail fall away to meet it?
29. **Build time.** Acceptable time for a change: under a second while
    editing, or several seconds behind a progress bar?

### G. Determinism and control

30. **Seeds across versions.** Builds are already deterministic across
    machines (a standing decision). Must a saved mansion also stay the
    same house after the generator is improved, or may a new version
    rebuild it differently?
31. **MCP.** Which actions should Claude have: add a mansion, set style
    and size, re-roll one room, list rooms and their furniture?

### H. Order

32. **First version.** What should come first: the exterior shell with
    windows and roof, or one furnished floor, or a whole small house
    plain?
33. **Reference houses.** Are there real houses, pictures or builds the
    result should look like?
34. **Anything never wanted?** Features, rooms or colours to leave out
    whatever the seed says.

---

## 6. Dependencies and open risks

### What must exist first

| Dependency | Where planned | Why the mansion needs it |
|---|---|---|
| The furniture keep list and per-kind settings | [furniture.md](furniture.md) Parts 0 and 2 | every room's contents; the styles are removed, so each room kind will set legs, backs and handles directly |
| Grand chandeliers, four-poster beds, Tiffany lamp | furniture.md Parts 4 to 6 | principal rooms and bedrooms |
| Round and pole bricks, with confirmed asset names | furniture.md Part 1 | turned posts, newels, finials, lamp stems; the names are still placeholders |
| Pillars (Pier and Tuscan at least) | [architecture.md](architecture.md) Part 1 | porch posts and porticos |
| The three-point arch | architecture.md Part 3 | window and door heads |
| The window form with glass, and a square head | architecture.md Part 4 and its open question 4 | every window |
| The glass intensity that looks right in the game | architecture.md 4.7, question 1 | windows, conservatory |
| Paintings, portraits, statue | [pictures-and-statue.md](pictures-and-statue.md) | walls, hall, garden |
| Plant categories and Landscape | [plants.md](plants.md) | conservatory, window boxes, grounds |
| New furniture kinds from question 17 | not yet planned | fireplaces, kitchen and bathroom fittings |
| The player's measurements (question 7) | not yet measured | the scale and the stairs |

### What is uncertain at brick scale

Spindles, turned posts, pierced bargeboards, fish-scale shingles and
glazing bars are all at or below one cell at figure scale (1.9). Each will
read as a row of single cells at best, and whether that looks like the
feature or like noise can only be judged from pictures. The same holds for
furniture shrunk to two thirds. Distinctness between the substyles rests
on outline (roof, tower, eaves), which is safe; distinctness between the
options folded into Queen Anne rests on colour and wall texture, which is
weaker.

### The largest risks

| Risk | Why | What would reduce it |
|---|---|---|
| Brick count | a detailed mansion is 150,000 to 300,000 bricks at figure scale and up to twice that at furniture scale (3.4); servers set a prefab limit whose default is unknown | a brick budget with detail tiers (question 28); measure the game's paste limit on a default server |
| Lights | 100 to 200 lamps against a per-player component quota | fewer lit lamps, or a setting (question 18) |
| Colours | 32 per form; a furnished house can need more | a group of forms, or fixed shared palettes (question 26) |
| Plans that fail | the old buildings failed on one seed in three or six (3.6) | a layout method that always succeeds (section 4); a test over many seeds |
| Build time | fitted parts (turrets, curved roofs, statues) and wallpaper patterns | lay out by rule where possible; time the parts early |
| Walkability | step height and slope unknown; doors that open need a new component | the measurements of question 7; question 21 |
| Coherence | rooms without windows, stairs through rooms, a feature where the style would not put it | rules from the sources (Flemming's two constraints, Kerr's layout numbers), and tests that count them |
| Span | a house with grounds can pass the 1,000-cell span | grounds as separate forms |


---

## 7. Integration strategy, part by part

The user ruled on 2026-11-18 that the mansion cannot be designed as one
piece. Seven parts each need a strategy of their own first: how the part
is generated, what it takes from the parts decided before it, and what it
hands on. The seven are the floor plan, the proportions, the levels and
staircases, the windows and doors, the plants (climbers and window boxes
among them), the porch with its brackets, and the roof shape. This section
proposes a strategy for each. Each is a proposal for the user to settle,
alongside the interview of section 5, and none of it is built.

The user gave two labelled drawings of Queen Anne houses with the ruling.
They are kept out of the repository, since one is a supplier's sheet and
the other a book's figure. Between them they name what the seven
strategies must be able to make:

| Part | What the drawings label |
|---|---|
| Massing | a complex, asymmetrical façade; irregular roof shapes mixing towers, bays, turrets, gables and dormers |
| Roof | a deep hip or gable roof; scalloped slate; cresting along the ridge; a decorated gable end with a bargeboard, and a finial at its top; tall decorative chimneys |
| Walls | siding; carved wooden panels; dentils under the eaves; a different material, texture or colour on each floor |
| Windows | 6/1 double-hung sashes; the Queen Anne window, with small square panes round the upper sash |
| Porch | a large porch with brackets or classical columns; porch posts, turned and sawn spandrels, running trim, brackets and corbels; a hand rail on sawn balusters; a newel with a finial at the foot of the steps |

### 7.1 One house model, decided in stages, built from existing forms

The proposal splits the generator in two. The first half decides the
house as data: a small model of boxes, rooms, storeys, openings and roof
planes, measured in cells, with no bricks in it. The second half turns
the model into forms the editor already builds, placed together on one
grid: walls as patterned Cubes, windows as the furniture window, plants
as Plant forms, furniture as furniture. The workspace already joins
overlapping forms on a grid into one build, and a form can be cut out of
what it joins (the **carve** setting), which is how a window can be set
into a wall.

Two faults of the old rule programs (3.6) argue for this split. They
decided the house and built its bricks in one pass over a grid of
letters, so a window could be no smaller than a grid cell and a bad seed
was found only after seconds of work. A model of boxes can be checked in
microseconds, before any brick is built: every room has a door, every
window lies on an outside wall with a room behind it, and no stair runs
through a room. Those checks become tests over hundreds of seeds. Each
form the model is built from also keeps its own tests and its own picture
tools, so a fault in the porch is found and judged as a porch.

The model is decided in stages. Each stage reads only what the stages
before it decided, and adds its own part:

| Stage | Reads | Adds to the model |
|---|---|---|
| 1. Proportions | the scale and the player's size | the module, storey heights, wall thickness, the sizes of doors, windows and steps |
| 2. Floor plan | proportions; the footprint type and size | the masses (the boxes of the house) and the rooms of each storey |
| 3. Levels and staircases | floor plan, proportions | floors, the stairwell, the stairs and their landings |
| 4. Roof | masses, proportions | a roof on each mass, the valleys where two meet, dormers, chimneys |
| 5. Porch | front door, plan, roof | the porch's deck, steps, posts, brackets, rail and roof |
| 6. Windows and doors | rooms, walls, stairs, roof, porch | the openings in each wall, each with its kind and size |
| 7. Plants | openings, porch, walls, the ground | window boxes, climbers, the garden |

A stage never changes what an earlier stage decided. When its part does
not fit, it gives up that part: a window with no room for it is left out,
and the wall is not moved to make room. That rule is what lets every seed
give a house, where the old programs failed on one seed in three to six
(3.6). The porch comes before the windows, against the order the user
listed the parts in, because the porch roof sets how high the upper
windows above it may start; the porch needs only the front door, which
the floor plan has already placed.

### 7.2 Proportions

One table of rules sizes everything from the player and the scale chosen
in question 6. Every later stage asks the table for a size and never
holds a number of its own. The player is now measured at 25 cells (3.1),
so figure scale is 7 cm to a cell. Section 1.7 gives the period's
storey heights, stair, eaves, bay and veranda sizes in feet, and the
table turns them into cells at the chosen scale.

The table also holds the house to the brick grid. A wall's height is a
whole number of its pattern's courses, so that clapboard or brick courses
do not end in a sliver at the eaves. A façade is a whole number of bays,
each a window and the pier beside it, as the split grammars of section 4
divide one ([Wonka et al. 2003](https://doi.org/10.1145/882262.882324)).
Roof pitches are whole-number slopes, the mapping 1.7 proposes: 1 to 1 or
steeper for Queen Anne and Gothic Revival, 1 to 2 for Italianate. A
consequence follows for the user: a slider for, say, ceiling height moves
in steps of a course, not of a cell.

Decisions: the scale (question 6), and whether the table's sizes are
fixed per style or exposed in the panel (question 24).

### 7.3 Floor plan

The plan is decided in two steps. The masses come first: a main block,
then wings, a tower and bays, from a fixed set of footprint types (L, T,
irregular Queen Anne, with or without a tower) sized by the module. The
rooms follow, by splitting each storey's masses into rectangles: the hall
and the stairwell first, the public rooms to the front, the service rooms
to the back. Marson and Musse's squarified subdivision does this and
always produces a plan ([Marson and Musse 2010](https://doi.org/10.1155/2010/624817)).
Flemming found that plan type and style vary independently in real
Queen Anne houses ([Flemming 1987](https://doi.org/10.1068/b140323)),
so one plan generator can serve every substyle.

The plan hands on: the rooms of each storey as rectangles with a kind;
for each stretch of outside wall, the room behind it; which rooms share a
door; and where the front door and the stairwell are.

Decisions: questions 8 to 10 (size, storeys, footprint) and 15 (rooms).

### 7.4 Levels and staircases

Storey heights come from the proportions table, and each floor is a slab
(a Cube with the plank pattern on top). The stairwell is a rectangle the
floor plan reserved in the hall, with the same footprint on every storey
the stair joins, which is what keeps a stair from running through a room.
The stair is the **Staircase** furniture kind (below), and its shape is
chosen to fit its well: a straight run, a dog-leg with a half landing, an
L with a quarter landing, or a spiral in a round or square well. Its riser and tread
come from the table, held to Kerr's rule that a lower riser takes a wider
tread (1.7).

Whether a player can walk the stair depends on a measurement not yet
taken (question 38 of the README): the highest step a player climbs
without jumping. If Kerr's riser, 3 cells at figure scale, is too high,
each step needs a ramp of glass or a hidden wedge inside it.

The balusters, hand rail and newel of the stair are the same parts as the
porch's (7.6), so one balustrade builder serves both, and the stairs serve
the porch steps too.

The user asked on 2026-11-18 for the staircase to be a procedural
furniture kind, **Staircase**, usable on its own as well as in the
mansion, with a **spiral** stair made procedurally as the straight stair
twisted round. The spiral is therefore the same generator as the straight
run: the same treads, risers, stringer, balusters and hand rail, laid
along a helix about a central post in place of along a line. Each tread
becomes a wedge-shaped sector, narrow at the post and wide at the outer
rail, and the turn per tread follows from the tread's depth measured on
the walking line, about two thirds of the way out from the post, where
the period's rule of riser and tread is held. The central post can be a
pole brick once phase 8 adds them. The furniture box sets the stair's
run and rise for a straight stair, and its width and rise for a spiral,
whose turn (a quarter, a half, a whole turn or more) follows from the
rise and the riser.

Decisions: question 22 (steps or ramps, a back stair), question 9 (attic
and cellar), and the step measurement.

### 7.5 Roof

Each mass gets a roof by rule: a hip or a gable on a box, a cone or a
bell on a round tower, a pyramid on a square one, a shed roof on a bay.
Where a wing meets the main block the two roofs overlap, and the
workspace's join makes them one build, the valley falling out of the
union. The straight skeleton is the general method for one roof over an
irregular footprint ([Aichholzer et al. 1995](https://doi.org/10.1007/978-3-642-80350-5_65)),
but a house of boxes does not need it: a roof per box, joined, gives the
same planes.

Existing forms give part of this. A gable is the Triangular arch with
depth, and a square tower's roof is the Pyramid form. A hipped roof and
a cone or bell on a round tower have no form yet. Dormers and chimneys
are placed from what is below them: a dormer over a room of the attic
storey, a chimney stack over each fireplace the furniture layout puts
against a wall.

Two risks belong to the roof. Scalloped slate is a pattern, and patterns
today go on flat faces and a box's sides only (3.3), not on a slope.
Cresting, bargeboards and finials are each a new small part, at or below
one cell thick at figure scale (6).

Decisions: question 11 (towers, dormers, cresting and the rest),
question 23 (attic and roof), and whether scalloped slate is worth a
sloped pattern.

### 7.6 Porch with brackets

The porch runs along the front on the side of the front door, and wraps
a corner where the footprint has one (the L). Its length is a whole
number of post bays. Its parts, with what builds each:

| Part | Built by |
|---|---|
| Deck | a slab with the plank pattern |
| Steps | the stair builder of 7.4 |
| Posts | the pillars of architecture.md Part 1, or turned posts of pole and round bricks (phase 8) |
| Brackets, spandrels, corbels, running trim | new small parts: sawn shapes laid flat in a plane of wedges, as the user's `Styled Bench.brz` shapes its ends |
| Hand rail, balusters, newel, finial | the balustrade builder shared with the stairs |
| Porch roof | the roof builder of 7.5: a shed or hipped roof |

The porch hands its roof's top edge on to the windows, which keep the
upper storey's sills above it.

Decisions: question 11 (a porch, and whether it wraps), and turned posts
against classical columns. At figure scale a porch post is 2 to 4 cells
across, which only the plain Pier and Tuscan fit (3.3).

### 7.7 Windows and doors

Windows are placed from the rooms behind the walls. Each room gets
windows on its outside walls, centred in the façade's bays, and windows
are stacked over each other from floor to floor within a mass, which
keeps an asymmetrical house orderly bay by bay. A window is left out
where the porch roof, a stair landing or an inside wall would cut it.
Doors follow the plan's list of rooms that share a door, and the front
door stands on the porch.

Each opening is the furniture window, carved into its wall: placed where
it goes, with **carve** set, so the wall gives up the room the window
takes. The window has the Arch form's head (round, pointed and the
rest) or none, for the flat head of a sash. Two windows the drawings
show need more than the window has today: the 6/1 double-hung sash (two
sashes, the upper of six panes) and the Queen Anne upper sash with its
border of small square panes. Both are glazing bar layouts, the kind the
glass texture's window grid lays, so they may come as layouts of that
grid. The stair landing takes the stained-glass window.

Decisions: question 13 (now partly answered, since the furniture window
has a flat head), question 21 (doors that open), and which window kinds
each substyle uses.

### 7.8 Plants, climbers and window boxes

The plants come last and fit round everything else:

- **Window boxes** go under chosen windows from the list of 7.7, sized to
  the sill, as the window box plant of the Potted category
  ([plants.md](plants.md) Part 4).
- **Climbers** grow up a wall from the ground, around the openings of 7.7
  and not over them, or up a porch post. The user's
  `Creeping Vine.brz` is the model: branch, fern and flower bricks over
  round and octagonal plates. It needs a climber kind in the Plant form,
  told which faces it may grow on.
- **The garden** is the Landscape form round the house, with a path to
  the porch steps.

The flower, fern and branch bricks are fixed in size (they cannot be
resized), so a climber's spread is counted in whole bricks.

Decisions: question 14 (grounds), and whether climbers are wanted on the
mansion or as a form of their own as well.

### 7.9 What follows for the order of work

Each part can be built and judged before the house exists, and most are
useful alone: a stair, a roof, a porch and a climber are each a form a
user might want in any build. The proposal is therefore to build phase 10
in steps, each ending in pictures for the user to judge:

1. The proportions table and the floor plan, shown as coloured floor
   boxes, one per room.
2. The stair, as a form of its own.
3. The roof, as a form of its own: hip, gable, cone, pyramid, shed.
4. The porch, as a form of its own, with the balustrade.
5. Windows and doors carved into walls, with the sash layouts.
6. The plants: window boxes and the climber.
7. The whole house, composed from the model.

### 7.10 Questions on the strategy

The user answered on 2026-11-18: I1, I2 and I3 yes, with the staircase as
a furniture kind that also makes a spiral stair (7.4); I4 left to
judgement, settled in 7.11.

- **I1. The split.** A house model decided first, then built from existing
  forms placed as a group: agreed? This also answers question 26 (one
  form or many) with many.
- **I2. The order.** Proportions, plan, levels, roof, porch, windows,
  plants, with a stage giving up its own part rather than changing an
  earlier one: agreed?
- **I3. Parts as forms.** Should the stair, roof, porch and climber each be
  a form the user can add on its own, before the mansion uses them?
- **I4. The drawings.** Which of the labelled parts are must-haves for a
  first house, and which can wait: cresting, bargeboards, dentils,
  spandrels, scalloped slate, carved panels?

### 7.11 What the first house covers

The user left the choice of the drawings' parts to judgement. The rule
applied is the one section 6 gives: a part that is more than a cell
across at figure scale reads in bricks, and one at or below a cell reads
as a row of single cells or as noise. The outline (roof, tower, porch,
chimneys) carries the style, so the parts that make the outline come
first.

| In the first house | Why |
|---|---|
| The irregular massing: main block, wing, tower or turret, bay | it is the outline that tells a Queen Anne house from a box (1.10) |
| Hip and gable roofs, cross gables, a tower's cone or pyramid, dormers | the outline again; each is a roof rule of 7.5 |
| Tall chimneys | large, simple boxes that read at any scale |
| The porch with posts, brackets, a hand rail on balusters, the newel with its finial, and steps | every drawing labels it; posts, brackets and balusters are each several cells at figure scale, and the balustrade is shared with the staircase |
| A finial at the apex of each gable and tower | one small upright part, a few cells tall |
| A plain bargeboard on each gable end | a band along the gable's edge, two cells deep, with a simple sawn edge at most |
| Siding on the walls, and a different texture or colour on each floor | the plank and brick patterns exist; a change from floor to floor is a choice of pattern per storey |
| 6/1 sash windows and the Queen Anne upper sash | glazing layouts of the glass texture's window grid (7.7) |

| Left for later | Why |
|---|---|
| Cresting along the ridge | an iron lace a cell or less thick, at the top of the roof where it is seen against the sky as noise |
| Dentils | blocks under the eaves at or below a cell each (section 6) |
| Turned and sawn spandrels, running trim, corbels | pierced or turned work finer than a cell; brackets stand in for them on the porch |
| Scalloped slate | needs patterns on sloped faces, which no pattern has yet (7.5) |
| Carved wooden panels | relief finer than a cell |

Each later part can be added to a built house without changing the
others, because each stage of 7.1 only adds to the model.
