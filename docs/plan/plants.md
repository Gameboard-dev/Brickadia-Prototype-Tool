# Plants: categories, cacti and succulents, fungi, potted plants, the Landscape form and trunks

This blueprint covers six pieces of work on the Plant form and its
neighbours. Four of them belong to phase 5 (fixes and reorganisation): the
six plant categories, the move of the plants in pots from Furniture to
Plant, Grass becoming the Landscape form, and the trunk audit. Two belong to
phase 6 (new content): cacti and succulents, and fungi.

Each part has the seven sections every blueprint has: research, data model,
algorithm, modules to reuse, how detail scales with size, tests, and open
questions. Lengths are in cells; a cell is one microbrick. For scale, a
figure in the game stands about thirty cells tall
([furniture.rs](../../core/src/furniture.rs), `Furniture::usual_size`), and
the trees today are 84 to 140 cells tall at their usual sizes
([tree.rs](../../core/src/tree.rs), `Tree::usual_size`).

Round, pole and hexagonal bricks are designed by another blueprint and their
Brickadia asset names are still to be looked up with the user. Where a part
here would suit one, it is named with a placeholder (`Round`, `Pole`, `Hex`),
and is placed by design where the part is known to be cylindrical, as the
user decided, and never by general fitting.

Contents:

1. [Plant categories](#part-1-plant-categories)
2. [Cacti and succulents](#part-2-cacti-and-succulents)
3. [Fungi, including giant mushrooms](#part-3-fungi-including-giant-mushrooms)
4. [The potted move](#part-4-the-potted-move)
5. [The Landscape form](#part-5-the-landscape-form)
6. [Trunk audit](#part-6-trunk-audit)
7. [The user's small builds](#part-7-the-users-small-builds-smaller-flowers-and-the-climbing-vine)
8. [Pots that hold their plants, Another on a trellis, the echeveria, and Size](#part-8-pots-that-hold-their-plants-another-on-a-trellis-the-echeveria-and-size)

---

## Part 1. Plant categories

### 1.1 Research summary

[tree.rs](../../core/src/tree.rs) has 24 kinds in one flat `Kind` enum and
one `KINDS` table of `(Kind, save word)`. The kind drop-down in
[panel.rs](../../editor/src/panel.rs) (`fn tree`) lists all 24 in that
order, with titles from a parallel array indexed by `kind as usize`. The
help entry `tree_kind` in [help.json](../../editor/src/help.json) already
groups them in prose: trees, bushes, flowers, "and reeds and grass", with
the cypress and the yucca among the bushes.

The table maps each kind into the user's six categories. Grass leaves the
Plant form for Landscape (part 5), so 23 kinds are mapped; the four plants
in pots arrive from Furniture (part 4), and the new cacti, succulents and
fungi follow in parts 2 and 3.

| Kind today | Save word | Category | Reason |
|---|---|---|---|
| Pine, Palm, Oak, Beech, Birch, Willow, DatePalm, ScotsPine, Cherry | `pine` ... `cherry` | Tree | each grows one trunk; all have the Trunk width slider (`Tree::has_trunk`) |
| Cypress | `cypress` | Tree | *Cupressus sempervirens* is a tree up to 35 m ([Wikipedia](https://en.wikipedia.org/wiki/Cupressus_sempervirens), the page the code cites), and the code gives it a trunk and the Trunk width slider. The help text calls it a bush today; that text changes. |
| Boxwood, Hedge, Hydrangea | `boxwood`, `hedge`, `hydrangea` | Bush | shrubs, grown on several stems |
| Reeds | `reeds` | Bush | a stand laid along a line, as a hedge is (`Tree::lies_along`); see question 1.7.1 |
| Peony, Sunflower, Tulip, Petunia, Daisy, Daffodil, Bed, Flower | as now | Flower | herbaceous flowering plants; `flower` is the single flower head |
| Yucca | `yucca` | Cacti & succulents | see 2.1.4 |
| Grass | `grass` | (leaves for the Landscape form) | part 5 |

Kinds keep their save words, so a category is never needed to read a save:
the category follows from the kind. Two words collide across namespaces
today and stay harmless, since each is read by its own line: the tree kind
`bed` (a flower bed) and the furniture kind `bed`; and from part 4 the tree
kind `trellis` and the old furniture kind `trellis`, which the reader maps
across.

### 1.2 Data model

The kind stays one flat enum, because it is what a save names, what seeds
the random numbers (the `salt` match in `Model::grown` is by name so that
adding a kind changes no other kind's plants), and what every per-kind
`match` dispatches on. A category is a property of a kind, kept in one
table, rather than a second enum level (`Kind::Tree(TreeKind)`), which would
change every `match` in the file and every save word for no gain.

```rust
// proposed: core/src/tree.rs
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Category { Tree, Flower, Bush, Potted, Fungi, Succulent }

/// One row per kind: its save word, its title in the menu, its category.
/// Replaces `KINDS`, the title array in `panel::tree`, and the kind list
/// in `report::parse_spec`'s error, which today are kept in step by hand.
pub struct KindInfo { pub kind: Kind, pub word: &'static str, pub title: &'static str, pub category: Category }

pub const KINDS: [KindInfo; 48] = [ /* the 23 kinds that stay (yucca among them), 4 potted, 12 new succulents, 9 fungi */ ];

impl Kind {
    pub fn info(self) -> &'static KindInfo;   // a lookup, never `KINDS[kind as usize]`
    pub fn category(self) -> Category { self.info().category }
}

impl Category {
    pub fn title(self) -> &'static str;       // "Tree", "Flower", "Bush", "Potted", "Fungi", "Cacti & succulents"
    pub fn kinds(self) -> impl Iterator<Item = Kind>;
}
```

`KINDS[spec.tree.kind as usize]` is used today in
[report.rs](../../core/src/report.rs) `spec_text`,
[panel.rs](../../editor/src/panel.rs) `for_kind` and
[mcp.rs](../../editor/src/mcp.rs). Each becomes `kind.info().word`, so the
table's order no longer has to match the enum's.

`Spec` is unchanged: `spec.form` stays `Form::Tree` (its save word stays
`tree`, and `plant` is already read as a synonym) and `spec.tree.kind`
carries the kind. No category is stored, so a form cannot hold a category
that disagrees with its kind.

The editor shows two drop-downs where it shows one:

1. Category, listing the six titles. Under the interface decision that
   drop-downs are alphabetised, the order is Bush, Cacti & succulents,
   Flower, Fungi, Potted, Tree.
2. Kind, listing only the kinds of the chosen category, alphabetised by
   title.

Changing the category selects the kind last used in that category during
this run of the editor, or the category's first kind, and calls
`State::usual_tree` as a change of kind does today (size and colours start
over). The remembered kind per category lives in `State` and is not saved.
`help.json` gains `tree_category`, and `tree_kind` becomes one line per
category so that `for_name` can show the line for the current category.

The MCP schema needs no new input: kind words stay unique across
categories, so `"tree": "saguaro"` is enough. The `add_form` description
lists the kinds under category headings, and `get_workspace` reports a
plant's `category` beside its kind so that Claude can describe it. A
`category` setting sent by a client is refused with a message that the kind
decides it, so that a mismatch cannot be sent.

### 1.3 Steps

1. Add `Category`, `KindInfo` and the new `KINDS` table; give every current
   kind its row (the table in 1.1).
2. Replace each positional use of `KINDS` (`spec_text`, `parse_spec`'s
   error text, `panel::for_kind`, the title array in `panel::tree`, the
   palette lookups in `mcp.rs`) with `Kind::info`.
3. Split the panel's kind drop-down into the two drop-downs above.
4. Rewrite `tree_kind` in `help.json` per category; add `tree_category`.
5. Update the `add_form` text in [mcp_tools.json](../../editor/src/mcp_tools.json)
   and add `category` to the plant's entry in `get_workspace`.

### 1.4 Existing modules to reuse

`tree::KINDS`, `Tree::of`, `Tree::usual_size`, `Tree::count_range`,
`Tree::has_trunk` and `Tree::lies_along` stay the per-kind tables they are.
`panel::for_name` already picks one line of a multi-line help entry by name,
which is all the category drop-down's help needs. `State::usual_tree` is
called unchanged on a change of kind.

### 1.5 How detail scales with size

Categories change no geometry. The least height a kind may be built at,
`Tree::least_height`, is 12 cells for every kind but grass; part 3 lowers it
to 6 for fungi and part 2 to 6 for the smallest succulents, since a
mushroom 6 cells tall is a cap on a stem and a pincushion cactus 6 cells
tall is a ball.

### 1.6 Tests

| Test | What fails it |
|---|---|
| `every_kind_has_one_category_and_every_category_has_kinds` | a kind missing from `KINDS`, listed twice, or a category with no kind |
| `kind_words_are_unique_and_survive_a_save` | two kinds with one save word; any kind whose `spec_text` does not read back to the same `Tree` through `parse_spec` |
| `every_old_kind_word_still_loads` | a save word of today (the 23 that stay, and `rose`, read as `peony`) that no longer reads |
| `the_category_menu_and_each_kind_menu_are_alphabetised` | an entry out of order, using the same comparison the interface blueprint fixes for every drop-down |
| `changing_category_keeps_the_last_kind_used_there` (editor) | the kind drop-down showing a kind of another category after a change of category |

### 1.7 Open questions

1. Reeds: Bush (with the hedge, since both lie along a line) or Flower?
   Neither fits botanically; they are herbaceous wetland plants. A third
   option is Landscape only, since a lawn already grows its own reeds round
   water (`Lay::reeds`), but a stand of reeds along a garden pond is a
   plant on its own and should stay reachable from Plant.
2. Should the Category drop-down follow alphabetical order, as the
   interface decision says for drop-downs, or the user's own order (Tree,
   Flower, Bush, Potted, Fungi, Cacti & succulents)? This blueprint assumes
   alphabetical.

---

## Part 2. Cacti and succulents

**Done in phase 8 (2026-11-18).** What was built differs from the design
below in these ways:

- Nine kinds, as the user chose (question 2.7.1): Saguaro, Organ pipe,
  Barrel, Candelabra, Prickly pear, Agave, Aloe, Echeveria, and the Yucca
  that was there. Cholla, Pincushion, Jade plant and String of pearls are
  not built. The Echeveria was taken out on 2026-11-19 (Part 8).
- Trunk is a setting of the yucca and the aloe (question 2.7.2), saved as
  a line of its own, `trunk = 0..100`: a Joshua tree and a quiver tree.
  The saguaro is drawn thicker than life (question 2.7.3).
- The pads, spoons and shelves are the proposed `Shape::Disc`, turned by a
  quaternion rather than a matrix (four numbers where nine would enlarge
  every part).
- Areoles are small pale balls on the crests, not a colour rule; spines
  are cones 0.9 thick, since thinner ones at a slant fitted as floating
  cells. The yucca's threads, the round and pole bricks (2.3.8) and the
  hooked spines' second cone on small barrels are left for later.
- Usual sizes: the agave 40 by 32 and the aloe 30 by 18, half their
  widths, where the table gave widths; the organ pipe's spread 30.

### 2.1 Research summary

#### 2.1.1 The growth forms

The forms below are those named in the brief and those the sources add.
"Distinct in bricks" asks whether a form can be told apart from every other
at the sizes the editor builds (10 to 200 cells tall), using silhouette,
surface pattern and colour, not colour alone.

| Form | Defining features (cited) | Distinct in bricks? |
|---|---|---|
| Saguaro, *Carnegiea gigantea* | One trunk with 12 to 30 ribs ([University of Arizona](https://yavapaiplants.extension.arizona.edu/carnegiea-gigantea)); arms start 7 to 9 ft up on a plant usually up to 30 ft and always grow upward ([Arizona-Sonora Desert Museum](https://desertmuseum.org/books/nhsd_cactus_.php)); arms up to 20 in thick on a 2.5 ft trunk, about 0.6 to 0.7 of it; white flowers at the tips of trunk and arms, red fruit (Arizona) | Yes: one column with a few upturned arms |
| Organ pipe, *Stenocereus thurberi* | Many narrow stems rise from ground level and rarely branch; stems about 15 cm thick with 12 to 19 ribs ([Wikipedia](https://en.wikipedia.org/wiki/Stenocereus_thurberi)); fruit on the upper third ([NPS](https://www.nps.gov/orpi/learn/nature/organ-pipe-cactus.htm)) | Yes: many stems from the ground, no trunk |
| Barrel, *Ferocactus* | Globular to columnar, unbranched, pleated (Desert Museum); *F. wislizeni* 20 to 30 ribs, hooked central spines, a ring of red, orange or yellow cups at the crown ([Arizona Arboretum](https://arboretum.arizona.edu/synder-preserve-ferocactus-wislizenii)) | Yes |
| Golden barrel, *Echinocactus grusonii* | A near sphere 40 to 80 cm across with 21 to 35 ribs, yellow spines and a woolly crown ringed with yellow flowers ([Wikipedia](https://en.wikipedia.org/wiki/Echinocactus_grusonii)) | Only by colour and a rounder outline: merged into Barrel |
| Prickly pear, *Opuntia* | Flat elliptical pads 4 to 16 in long, up to 9 in wide and 3/4 in thick, with glochids; flowers and red to purple fruit on the pad edges ([NC State Extension](https://plants.ces.ncsu.edu/plants/opuntia/common-name/prickly-pear-cactus)) | Yes: flat pads at angles |
| Cholla, *Cylindropuntia* | Cylindrical joints, not pads; barbed spines in papery sheaths ([Wikipedia](https://en.wikipedia.org/wiki/Cylindropuntia)); jumping cholla has hanging chains of fruit, teddy-bear cholla a trunk with side branches near the top ([Desert Museum](https://desertmuseum.org/books/nhsd_cactus2.php)) | Yes from about 40 cells tall: a small tree of jointed sticks with a pale halo |
| Hedgehog, *Echinocereus* | Clusters of short stems 1 to 60 cm with 4 to 26 ribs; flower buds burst through the side of the stem, not the tip ([Wikipedia](https://en.wikipedia.org/wiki/Echinocereus)) | Only by flower placement: folded into Organ pipe (2.1.3) |
| Pincushion, *Mammillaria* | Tubercles in place of ribs, arranged in two sets of spirals; a ring of small flowers near the tip; solitary or mounds of up to 100 heads ([Wikipedia](https://en.wikipedia.org/wiki/Mammillaria); Desert Museum) | Yes from a head about 8 cells across: a checker of bumps in place of ribs |
| Candelabra euphorbia, *Euphorbia ingens* | Not a cactus: a thick trunk under a crown of segmented, upcurving branches 3.5 to 7.5 cm thick with 5 ridges; paired spines 0.5 to 2 mm; small greenish-yellow flowers on the top segment ([Wikipedia](https://en.wikipedia.org/wiki/Euphorbia_ingens)); no areoles, paired thorns, milky sap ([Naples Botanical Garden](https://www.naplesgarden.org/?p=11598)) | Yes: a bare trunk, many thin segmented branches with sharp ridges and no pale spine dots |
| Agave, *Agave americana* | A stemless rosette 1.8 to 3 m across of grey-green leaves with marginal teeth and a terminal spike; flowers once after 10 to 30 years on a branched mast 8 to 9 m tall, then dies ([Wikipedia](https://en.wikipedia.org/wiki/Agave_americana)) | Yes: broad grey leaves, and the mast |
| Aloe, *Aloe vera*, *A. arborescens* | Stemless or short-stemmed rosettes of thick leaves, sometimes white-flecked, with small white marginal teeth; yellow or red tubular flowers on a spike ([Wikipedia](https://en.wikipedia.org/wiki/Aloe_vera), [Wikipedia](https://en.wikipedia.org/wiki/Aloe_arborescens)) | Yes: narrower green leaves, and the spike of hanging tubes |
| Echeveria and Sempervivum | Tight ground-level rosettes of fleshy spoon-shaped leaves, blue-green, grey or pink, often red-edged ([NC State, Echeveria](https://plants.ces.ncsu.edu/plants/echeveria/)); *Sempervivum* rosettes 3 to 4 in with red-tipped pointed leaves and "hen and chicks" offsets ([NC State, Sempervivum](https://plants.ces.ncsu.edu/plants/sempervivum-tectorum/)) | One form: merged as Echeveria with offsets |
| Haworthia | Rosettes 3 to 30 cm, dark green, some with translucent windows; the zebra plant has white tubercles in crossbands ([Wikipedia](https://en.wikipedia.org/wiki/Haworthia)) | Not from a small aloe except by colour: merged into Aloe as a colour set |
| Jade plant, *Crassula ovata* | A rounded shrub up to 2.5 m on a trunk up to 9 cm thick; oval leaves in opposite pairs, often red-edged; white or pink star flowers in end clusters ([Wikipedia](https://en.wikipedia.org/wiki/Crassula_ovata)) | Yes: a thick-stemmed shrub of single round leaves |
| String of pearls, *Curio rowleyanus* | Trailing stems 1 to 3 ft carrying spherical leaves 1/4 to 1/3 in across ([NC State](https://plants.ces.ncsu.edu/plants/curio-rowleyanus/)) | Yes, as strands of one-cell beads; mainly for a hanging basket |
| Quiver tree, *Aloidendron dichotomum*; Joshua tree, *Yucca brevifolia* | Branched trunks with rosettes at the branch tips; the quiver tree forks repeatedly in two ([Wikipedia](https://en.wikipedia.org/wiki/Aloidendron_dichotomum)), the Joshua tree branches after flowering ([Wikipedia](https://en.wikipedia.org/wiki/Yucca_brevifolia)) | Yes, but see question 2.7.2 |

#### 2.1.2 What survives, and why

Thirteen kinds are proposed: Saguaro, Organ pipe, Barrel, Pincushion,
Prickly pear, Cholla, Candelabra (the euphorbia), Agave, Aloe, Echeveria,
Yucca (moved, 2.1.4), Jade plant and String of pearls.

Five forms are dropped as kinds of their own, each for a stated reason:

- Golden barrel becomes a colour set of Barrel. Its rounder outline is
  the Barrel kind at a height equal to its spread, which the size sliders
  already give.
- Hedgehog cactus becomes Organ pipe at a short height. In bricks both
  are several ribbed stems from the ground. The one trait that is the
  hedgehog's own, flowers bursting from the side of the stem, becomes a rule
  of the Organ pipe kind: stems shorter than four times their width carry
  their flowers on their sides, taller ones at their tips.
- Sempervivum becomes Echeveria with offsets and a red-tipped colour
  set. At brick scale both are a tight rosette of short fleshy leaves.
- Haworthia becomes Aloe with a zebra colour set (white cross bands).
  A rosette 3 to 30 cm across is a small aloe in bricks; the bands are
  visible from about 20 cells across and the colour set gives them.
- Euphorbia candelabrum and *E. ingens* are one form in bricks; the
  kind is called Candelabra.

#### 2.1.3 Ribs, tubercles and phyllotaxis

Ribs and leaves follow the same rule of spacing that the plants here
already use. Vogel's model puts point $`k`$ at radius $`c\sqrt k`$ and angle
$`k \times 137.5^\circ`$ ([Golden angle](https://en.wikipedia.org/wiki/Golden_angle),
[MathWorld](https://mathworld.wolfram.com/VogelSpiral.html));
`tree::vogel` implements it and `tree::GOLDEN_ANGLE` holds the angle. The
crossing spirals (parastichies) such an arrangement shows come in
consecutive Fibonacci numbers ([Jean, arXiv](https://ar5iv.arxiv.org/html/1002.0622)).
In *Mammillaria* the range of patterns is narrow, with the main Fibonacci
pattern dominant ([Acta Societatis Botanicorum Poloniae](https://pbsociety.org.pl/journals/index.php/asbp/article/view/882),
seen as a search abstract), and a barrel cactus measured over 100 plants
added ribs through the Fibonacci sequence as it grew (Robberecht and Nobel
1983, *Annals of Botany* 51:153, seen as a search abstract only). No source
found gives specific spiral counts for *Mammillaria*, so the generator lets
the Vogel arrangement produce whatever counts it produces and does not set
them.

Rib counts in nature (12 to 35) exceed what a stem in bricks can show. A
rib reads as a rib when its crest is at least about 2.5 cells from the next
and its groove is at least one cell deep. On a stem of radius $`R`$ cells
that allows at most

```math
n_{\max} = \left\lfloor \frac{2\pi R}{2.5} \right\rfloor
```

ribs: 10 on a stem of radius 4, 15 on one of radius 6. The generator takes
the kind's natural count and caps it by $`n_{\max}`$, so a saguaro trunk
of radius 6 has 15 ribs and one of radius 3 is smooth (2.5).

#### 2.1.4 Yucca

Yucca belongs in Cacti & succulents. Botanically it is in Asparagaceae,
subfamily Agavoideae, with *Agave* as the subfamily's type genus
([Yucca](https://en.wikipedia.org/wiki/Yucca), [Agavoideae](https://en.wikipedia.org/wiki/Agavoideae);
both place it there after APG III and APG IV). Horticulturally it is
grouped with succulents: Colorado State University Extension lists
*Y. filamentosa* under the habit "Cactus/Succulent"
([CSU Extension](https://adams.extension.colostate.edu/horticulture/golden-sword-yucca/),
seen as a search snippet). The case against is that yucca leaves are less
succulent than an agave's, stiff and fibrous, and University of California
IPM describes *Agave* as succulent perennials but *Yucca* only as trees,
shrubs or perennials with fleshy or tough leaves
([Wikipedia](https://en.wikipedia.org/wiki/Yucca),
[UC IPM](https://ipm.ucanr.edu/PMG/GARDEN/PLANTS/agave.html)).
Visually the case for moving it is stronger than the botanical one: a yucca
is a rosette of sword leaves, the same silhouette as an agave, and the
existing code says so (`tree::yucca` is documented as "*Yucca filamentosa*
or an agave"). A gardener looking for it would look beside the agave, not
beside the boxwood.

Moving it requires that Yucca and Agave stop being the same plant in
bricks. The yucca keeps its long thin flexible blades (with curling white
threads on *Y. filamentosa*, [Wikipedia](https://en.wikipedia.org/wiki/Yucca_filamentosa))
and its spike of hanging cream bells; the agave has broad thick grey-blue
leaves with teeth and a terminal spine and a branched mast with yellow
clusters. The difference test in 2.6 enforces that.

### 2.2 Data model

The new kinds are rows of the proposed `KINDS` table (part 1), category
`Succulent`. They use the four generic settings every plant has
(`fullness`, `count`, `bend`, `extras`), labelled per kind in the panel as
today, so no field is added to `Tree`.

| Kind (save word) | Usual height, spread | Count | Fullness | Bend | Extras |
|---|---|---|---|---|---|
| Saguaro (`saguaro`) | 120, 30 | arms, 0 to 8 | spines | how far the arms droop (old plants) | flowers and fruit at the tips |
| Organ pipe (`organpipe`) | 90, 40 | stems, 3 to 30 | spines | how far the stems splay | flowers (tips, or sides on short stems) |
| Barrel (`barrel`) | 30, 16 | ribs, 8 to $`n_{\max}`$ | spine length | lean | ring of flowers at the crown |
| Pincushion (`pincushion`) | 14, 8 | heads, 1 to 30 | wool and spines | globe (0) to column (100) | ring of flowers |
| Prickly pear (`pricklypear`) | 40, 30 | pads, 3 to 60 | pad size | sprawl | flowers or fruit on the rims |
| Cholla (`cholla`) | 60, 24 | joints, 6 to 80 | spine halo | droop of side branches | hanging chains of fruit |
| Candelabra (`candelabra`) | 110, 40 | branches, 4 to 40 | crown density | how far branches spread before rising | flowers and red capsules |
| Agave (`agave`) | 40, 50 | leaves, 8 to 60 | leaf width | recurve of the leaves | flower mast |
| Aloe (`aloe`) | 30, 24 | leaves, 8 to 40 | leaf width | spread | flower spike |
| Echeveria (`echeveria`) | 10, 12 | leaves, 12 to 80 | offsets (0 none, 100 a crowded mat) | how open | arching flower stalk |
| Yucca (`yucca`) | 34, 24 (as now) | blades (as now) | blade width | bend of the blades | in flower (as now) |
| Jade plant (`jade`) | 40, 30 | main branches, 2 to 8 | leaf density | gnarl | flowers |
| String of pearls (`pearls`) | 30, 12 | strands, 3 to 30 | bead spacing | sway | flowers |

The parts a succulent is made of need one new solid. A prickly pear's pad
and an echeveria's leaf are flattened ellipsoids at an angle, and
`Shape::Blob` is an ellipsoid aligned with the axes only. The proposed
shape is the same ellipsoid with a rotation:

```rust
// proposed: a variant of tree.rs `Shape`
/// An ellipsoid at any angle: `turn` takes a point into its own frame,
/// where it is `Blob`. Its distance is Blob's, which is never more than
/// the true distance, and turning a point changes no length.
Disc { c: DVec3, turn: glam::DMat3, inv: DVec3, least: f64 },
```

Colour numbers reuse the tree's eight so that the palette machinery in
[paint.rs](../../editor/src/paint.rs) works unchanged: `TRUNK` for woody
trunks (candelabra, jade, yucca), `LEAF`, `LEAF_DARK` and `LEAF_LIGHT` for
the body's three tones (crest, groove, lit top), `TOP` for areole wool,
`EXTRA` for spines and teeth, `STAR` for flowers and `LIMB` for fruit.

Each kind gets palettes in `paint::palettes` under its save word, two or
three each: Barrel has "Fishhook barrel" (red spines) and "Golden barrel";
Aloe has "Aloe vera", "Coral aloe" and "Zebra haworthia"; Echeveria has
"Blue echeveria" and "Hens and chicks".

### 2.3 Algorithm

All kinds are grown as plants are today: `Grown` collects parts, `Model`
files them in buckets and is fitted cell by cell (`fit_volume`), and
`Model::colour` gives each brick its part's number. Five builders cover the
thirteen kinds.

#### 2.3.1 Ribbed stem (saguaro, organ pipe, barrel, candelabra)

A ribbed stem is the union of a core and one tube along each rib crest. The
brief suggested modulating the radius with angle, $`r(\theta) = R\,(1 - a + a\,\lvert\cos(n\theta/2)\rvert^{p})`$,
the same outline the rug uses for its flowers (docs/algorithm.md, "Small
things are drawn on the grid"). As a distance function that formula is
not safe: for $`p < 1`$ its slope is unbounded at the groove, and the
fitter skips empty space by trusting distances (see the comments on
`Shape::Cone` and on `Grown::leaves` in [tree.rs](../../core/src/tree.rs),
which reject a smoothly modulated distance for this reason). A union of
round cones is exact. The formula still sets the targets: the crest at
radius $`R`$ and the groove at $`R(1-a)`$.

With $`n`$ crest tubes of radius $`\rho`$ whose centres are $`c = R - \rho`$
from the axis, the outline half way between two crests is at

```math
r_{\mathrm{groove}} = c\cos\frac{\pi}{n} + \sqrt{\rho^2 - c^2\sin^2\frac{\pi}{n}}
```

and the groove is $`R - r_{\mathrm{groove}}`$ deep. For example, a stem of
radius 6 with 10 ribs and crest tubes of radius 1.6 has $`c = 4.4`$ and a
groove 0.97 of a cell deep, which is one cell in bricks. The builder solves
for $`\rho`$ given the wanted depth $`aR`$ (one cell at the least), and
fills the core with a cylinder of radius $`r_{\mathrm{groove}}`$. Narrow
crest tubes on a thinner core give the sharp wing-like ridges of the
candelabra; wide ones give the saguaro's rounded ribs.

Each tube is a chain of `Shape::Cone` along the stem's centreline, offset
by the crest's angle, so a stem that bends (an arm leaving the trunk) keeps
its ribs round the bend. A slow twist of the crest angle with height gives
spiral ribs.

- Saguaro. One trunk of radius $`h/12`$ (thicker than life, which is
  about $`h/20`$, so that ribs show; see 2.5), with a domed top. Arms leave
  between 0.25 and 0.55 of the height, at angles a golden angle apart round
  the trunk, run out level for one to two arm radii, turn up through a
  quarter circle, and rise parallel to the trunk to 0.6 to 0.9 of its
  height. Arm radius is 0.65 of the trunk's. Bend lowers the elbow and lets
  an arm droop below level before it rises, as old saguaros do.
- Organ pipe. Count stems from a short shared base, placed by
  `tree::vogel` round it, each leaning out by bend and curving upright, of
  heights 0.6 to 1.0 of the plant's.
- Barrel. One stem whose centreline is short and whose radius follows
  an ellipse in height (a ball, or a squat column when taller than wide),
  with a sunken woolly crown (`TOP`). Bend leans the whole body.
- Candelabra. A round bark trunk (`TRUNK`, eight-sided by
  `Grown::trunk`) to 0.3 to 0.45 of the height, then branches in whorls
  that run out and up. Each branch is segments 3 to 6 branch radii long,
  pinched to 0.7 of the radius at each joint. Four or five sharp ribs; no
  areoles; thorns in pairs.

#### 2.3.2 Areoles and spines

Areoles are coloured, not built, below the size threshold in 2.5. Along
each crest tube, an areole sits every $`s`$ cells ($`s`$ = 3 at the least).
`Model::shade` already has kind-specific colour rules (a birch's bark
marks, a cherry's lenticels); the new rule colours a brick `TOP` when it
lies on a crest part within 0.6 of a cell of an areole's place along it.
The candelabra has no areoles; it has pairs of `EXTRA` cells either side
of each crest at the same spacing.

Above the threshold, each areole carries spines as parts: a central spine
as a round cone of radius 0.55 reaching 2 to 3 cells radially out (the
least that survives the fit, as `TWIG` notes for branches), and on a
barrel a hooked tip as a second, bent cone. Radial spines stay as colour.

#### 2.3.3 Tubercles (pincushion)

A pincushion head is a ball or short column. Its tubercles are $`N`$
points spread over its surface by the spherical form of Vogel's model:
point $`k`$ is at height $`z_k = 1 - (2k+1)/N`$ on the unit body and at
the angle $`k \times 137.5^\circ`$. Each is a cone from inside the body to
one cell proud of it, with a `TOP` wool cell at its tip. $`N`$ is chosen so
that neighbouring tubercles are 2.5 to 3 cells apart. The two families of
spirals then appear without being placed. The flower ring is 8 to 16 small
cups on a circle at 0.75 to 0.9 of the head's height. A mound places Count
heads by `tree::vogel` and sizes them 0.6 to 1.0.

#### 2.3.4 Jointed segments (prickly pear, cholla)

Both grow a graph of segments from the ground. Each segment bears one to
three children at its far end, each turned 20 to 50 degrees from the
parent's long axis and rolled about it by a random angle, and each 0.85 to
1.0 of its parent's size. Growth stops at Count segments.

- Prickly pear. A segment is a `Disc` with aspect 1.3 to 2 and
  thickness two cells at the least. Children sit on the upper rim, rolled
  0 to 90 degrees so the pads face many ways. Areoles are a diagonal
  lattice of `TOP` dots on both faces in the pad's own frame. Flowers
  (cups) and fruit (red `LIMB` ovals) sit on the upper rim.
- Cholla. A segment is a round cone 4 to 8 radii long. A pale halo of
  spines is a second, one-cell-larger tube shaded `EXTRA` where value noise
  is above a threshold, so the outline is fuzzy. Extras hangs chains of
  fruit blobs from branch tips.

#### 2.3.5 Rosettes (agave, aloe, echeveria, yucca)

Leaf $`k`$ of $`N`$ leaves the crown at azimuth $`k \times 137.5^\circ`$,
with age $`t_k = (k + 1/2)/N`$; its angle from upright grows with age,
$`\varphi_k = \varphi_0 + (\varphi_1 - \varphi_0)\,t_k^{0.8}`$, as the
existing `yucca` does. The kinds differ in the leaf:

- Agave. A thick lanceolate leaf as two ribs of cones meeting at the
  tip (the yucca's construction), but with a third, central rib so the
  leaf is channelled and a cell or more thick. Teeth are single `EXTRA`
  cones every 2 to 3 cells along both edges, and the tip is a dark `EXTRA`
  spine 2 to 4 cells long. Extras raises a mast two to four times the
  rosette's height, branching near its top into level side branches with
  yellow `STAR` clusters.
- Aloe. Narrower, more upright leaves, flecked white by a value-noise
  rule in `Model::shade`, with small pale teeth from 30 cells across.
  Extras raises an unbranched spike of hanging tubular flowers.
- Echeveria. Short spoon leaves as `Disc` parts with a pointed tip
  cone, 12 to 80 of them, packed so the outer leaves lie nearly flat and
  the inner stand up. Offsets are small rosettes of the same build on
  short stolons, placed by `tree::vogel` round the mother.
- Yucca. As today, with the threads of *Y. filamentosa* as one-cell
  curls along the blade edges from 40 cells across.

#### 2.3.6 Jade plant and string of pearls

- Jade plant. A stout trunk (`Grown::trunk`) forking two or three times
  into thick branches by da Vinci's rule, as `broadleaf` does. Leaves are
  small thick `Disc` parts in opposite pairs, each pair turned 90 degrees
  from the last up a branch (opposite pairs, [Wikipedia](https://en.wikipedia.org/wiki/Crassula_ovata);
  the quarter turn between pairs is the usual decussate arrangement and an
  assumption here). Leaf edges are coloured red (`LEAF_DARK`) by a shade
  rule. Flowers are `STAR` dots in clusters at the tips.
- String of pearls. Strands hang from the plant's foot over a rim,
  each a path that falls and sways by bend, with a bead (`Blob`, radius
  0.6 to 1.0) every 2 to 3 cells. It is added to the basket's plant list
  (part 4).

#### 2.3.7 Flowers

A cactus flower below 6 cells across is one to three `STAR` cells. From 6
to 12 it is a funnel: a cone opening outwards with a ring of petal-tip
blobs. From 12 cells it is grown by `bloom::petal`, the machinery of the
single flower head, with a table of many narrow tepals in the way the
water lily's table is built.

#### 2.3.8 Round and pole bricks

Where ribs cannot show (stem radius under 4, 2.5), a saguaro or organ-pipe
stem is a cylinder, and a stack of `Round` pieces would read better than an
eight-sided column of cubes and wedges. A cholla joint one to two cells
thick is a `Pole`. A pincushion head under 6 cells across is a `Round`
piece with its wool on top. These are placed by design where the builder
knows the part is a cylinder, never found by the fitter.

### 2.4 Existing modules to reuse

| What | Where |
|---|---|
| Parts, buckets, cell-by-cell fit, colouring | `Grown`, `Shape::Cone`, `Shape::Blob`, `Model::new`, `Model::colour` in [tree.rs](../../core/src/tree.rs); `fit_volume::fit_volume` |
| Phyllotaxis | `tree::vogel`, `tree::GOLDEN_ANGLE`, `standing` (placing plants of a clump) |
| Eight-sided trunks | `Grown::trunk` |
| Forking by da Vinci's rule | `broadleaf` and its `Shoot` queue, for the jade plant |
| Sword leaves | `yucca` and `blade` |
| Large flowers | `bloom::petal` and the flower tables in [tree/bloom.rs](../../core/src/tree/bloom.rs) |
| Kind-specific colour rules | `Model::shade` (the birch and cherry arms show the pattern) |
| Value noise for flecks and halos | `tree::noise`, `tree::hash` |

### 2.5 How detail scales with size

The thresholds are in stem radius $`R`$ (cells) for the columnar kinds and
in rosette or pad width for the others.

| Size | Columnar (saguaro, organ pipe, barrel, candelabra) | Pincushion | Pads and joints | Rosettes |
|---|---|---|---|---|
| Small ($`R < 4`$; rosette under 12 across) | smooth cylinder, areoles as one `TOP` stripe per would-be rib, flowers 1 to 3 cells | a ball, wool on top, flower ring as dots | pads 2 cells thick, no areoles; cholla joints as `Pole` | 8 to 16 leaves, no teeth |
| Medium ($`4 \le R < 8`$; 12 to 40 across) | ribs to $`n_{\max}`$, areoles coloured on crests, flower funnels | tubercles 2.5 to 3 apart, wool tips | areole lattice, flowers on rims | full leaf count, teeth as colour, terminal spine |
| Large ($`R \ge 8`$; over 40 across) | central spines as parts, hooked on the barrel, groove depth 2 cells | tubercles with a central spine each | glochid tufts, fruit with a navel | teeth as parts; agave leaf imprints (lighter bands) |
| Very large (over 150 tall) | twisted ribs on old trunks, woody scars (`TRUNK`) at the saguaro's foot | not offered (a pincushion is not 150 tall) | cholla trunk becomes woody below | the agave mast flowers as clusters of separate `STAR` blobs |

### 2.6 Tests

| Test | What fails it |
|---|---|
| `a_saguaro_is_one_trunk_and_its_arms_turn_up` | the slice at 15% height having more than one stem; any arm whose top is not higher than where it left the trunk |
| `an_organ_pipe_is_many_stems_from_the_ground` | the slice at 15% height having fewer separate stems than `count.min(3)` |
| `ribs_are_as_many_as_fit_and_a_cell_deep` | a stem slice whose outline's radius, sampled at 720 angles, has a dominant angular frequency other than the rib count, or a crest-to-groove difference under one cell where $`R \ge 4`$ |
| `a_pincushion_has_tubercles_not_ribs` | the angular frequency of its outline at one height differing by less than 30 degrees of phase from the next layer up (ribs line up from layer to layer; tubercles in spirals do not) |
| `pads_are_flat_and_joints_are_round` | a prickly-pear pad whose cells have a ratio of largest to smallest principal axis under 3; a cholla joint whose ratio is over 1.5 across its axis |
| `rosette_leaves_are_a_golden_angle_apart` | as `seeds_of_a_head_are_a_golden_angle_apart_and_evenly_packed`, for the leaf azimuths of agave, aloe, echeveria and yucca |
| `agave_and_yucca_are_not_one_plant` | the yucca's mean leaf width over the agave's at the same size over 0.6; the agave with no `EXTRA` tooth cells |
| `the_candelabra_has_no_areoles_and_segmented_branches` | any `TOP` cell; a branch whose radius does not pinch at least once |
| `each_succulent_is_one_plant_per_seed_and_another_for_another` | the bricks of one seed differing between runs or between thread counts; two seeds giving the same bricks |
| `a_succulent_builds_in_about_a_second` | any kind at its usual size over 1.5 s in release, as `a_tree_a_hundred_tall_builds_in_about_a_second` does |
| `succulents_stay_within_their_box` | bricks outside `height` and `spread` plus the stated margin |

### 2.7 Open questions

1. Are thirteen kinds the right number to start with, or should the first
   release be the columnar four, the pads and the rosettes (nine kinds),
   with the jade plant, string of pearls, cholla and pincushion after?
2. Tree forms: the Joshua tree and the quiver tree are distinctive and
   would suit a desert scene. They could be a "Trunk" setting on Yucca and
   Aloe (0 for stemless, up to a branched tree) rather than kinds of their
   own. Wanted now, later, or not at all?
3. The saguaro is drawn thicker than life ($`h/12`$ rather than about
   $`h/20`$) so that ribs show at usual sizes. Acceptable, or should it keep
   true proportion and show ribs only when large?

---

## Part 3. Fungi, including giant mushrooms

**Done in phase 8 (2026-11-18).** The nine kinds were built, without
the stinkhorn and the bonnet and with no mushroom houses (questions 3.7.1
and 3.7.3). On seeing them in the editor the user kept four, the fly
agaric, porcini, chanterelle and bracket, and took out the field
mushroom, morel, parasol, puffball and shaggy ink cap (2026-11-19): they
"lack the distinct shapes and aesthetically pleasing structure for
in-game placement". Their code is gone. A save naming one opens as the
porcini, or the chanterelle for a morel (`tree::RETIRED`), and MCP
refuses them with the word to send. The rest of this part describes the
nine as designed. What differs from the design below:

- The caps are not fitted by the lathe fitter (3.3.1): that fits a
  form's whole solid. They are a new part, `Shape::Spun`, a round cone in
  the half-plane spun about an axis, whose distance is exact; a leaning
  clump member uses the same part about its own axis.
- The habit (3.3.5) was built as a setting, Standing, of one alone, a
  troop, a clump or a fairy ring, and taken out on the user's using it
  (2026-11-19): "just confusing". A fungus is one alone at a count of 1
  and otherwise a troop, placed by dart throwing (half the darts near a
  mushroom already placed, for clusters) with caps never closer than
  their radii, a seventh more and two cells; the troop spreads wider than
  the dot when it must, so the count works alone. A save's `fungus` line
  is read and set aside; MCP refuses it, naming the count.
- The stage slider was taken out with it: a troop has a stage from its
  seed, and each mushroom its own near that and its neighbours'. The
  chanterelle's bend, its margin's waviness, is kept.
- The porcini's net was built as colour (Worley's pattern) and taken out
  (2026-11-19): it could not be seen even on a large porcini.
- The tick for walking through reads "Mushrooms can be walked through"
  for fungi, and makes a mushroom passable stem and all. Changed on
  2026-11-19 at the user's word ("Mushroom stems remain collidable"): it
  reads "Mushroom caps can be walked through", and the stem, ring and
  volva stay solid.
- The chanterelle's false gills do not fork.
- Fungi are not planted by the Landscape's Randomize (question 3.7.2 is
  still open).
- The usual sizes of 3.2 (12 to 40 tall, some taller than a player) were
  far too large (the user, 2026-11-18). Each now starts at about its
  real size beside a player 25 microbricks tall, a microbrick being about
  7 cm (height by cap half width, in microbricks): fly agaric 7 by 3,
  porcini 6 by 3, chanterelle 6 by 2.5, and a bracket's shelves 4 out on a stack 10 high. A fungus may reach a single
  microbrick to a side, and has no ring under a cap 10 across.
- A fly agaric 250 tall (its cap 234 across) is 153,000 to 162,000
  bricks and takes about 4 s in release, not the 2 s and 150,000 of
  3.6: its cap's two faces alone are some 86,000 cells. Gills are held to
  4.5 cells deep, which brought it down from 256,000.

### 3.1 Research summary

Measurements are from First Nature's species pages unless another source
is named; ratios are computed from the ranges given.

| Form | Silhouette and features (cited) | Distinct in bricks? |
|---|---|---|
| Fly agaric, *Amanita muscaria* | Cap 10 to 20 cm, domed then flat; stem 10 to 25 cm by 1.5 to 2 cm; white free crowded gills; hanging grooved ring; swollen base with rings of volval scales; young cap covered in pointed white warts that become sparse patches ([First Nature](https://www.first-nature.com/fungi/amanita-muscaria.php)). Growth from a universal veil "egg", through a button whose gills are hidden by the partial veil, to an open cap with the veil hanging as a ring ([ANBG](https://anbg.gov.au/fungi/deathcap-development.html)) | Yes: red cap with raised white warts, a skirt, a bulb |
| Porcini, *Boletus edulis* | Cap 10 to 30 cm; stem 10 to 20 cm tall and up to 10 cm thick, club or barrel shaped, with a white net near the top; pores, not gills, white then olive-yellow ([First Nature](https://www.first-nature.com/fungi/boletus-edulis.php)) | Yes, by the fat stem (a third to a half of the cap's width) and no ring |
| Parasol, *Macrolepiota procera* | A ball on a stalk ("drumstick") opening flat with a small central umbo; cap 10 to 25 cm with brown scales; stem up to 30 cm by 1 to 1.5 cm with a bulb and snakeskin bands; large double movable ring ([First Nature](https://www.first-nature.com/fungi/macrolepiota-procera.php)) | Yes: a very thin tall stem under a wide flat disc |
| Shaggy ink cap, *Coprinus comatus* | Cap 5 to 15 cm tall and up to 6 cm wide, a long bell with large recurved scales; it dissolves into black ink from its lower edge up ([First Nature](https://www.first-nature.com/fungi/coprinus-comatus.php)) | Yes: a tall shaggy bell, height about twice width |
| Chanterelle, *Cantharellus cibarius* | A yellow funnel up to 10 cm with a wavy margin; forked false gills running down the stem; stem merging into the cap; in clumps ([First Nature](https://www.first-nature.com/fungi/cantharellus-cibarius.php)) | Yes: an inverted cone |
| Bracket fungi | Artist's conk *Ganoderma applanatum* 15 to 50 cm wide and 5 to 10 cm thick with growth ridges, in tiers ([First Nature](https://www.first-nature.com/fungi/ganoderma-applanatum.php)); hoof fungus *Fomes fomentarius* up to 20 cm deep at its attachment ([First Nature](https://www.first-nature.com/fungi/fomes-fomentarius.php)); chicken of the woods *Laetiporus sulphureus* in yellow and orange tiers ([First Nature](https://www.first-nature.com/fungi/laetiporus-sulphureus.php)) | One form: shelves on wood; species are colour sets and a thickness |
| Oyster, *Pleurotus ostreatus* | Shell-shaped caps 5 to 18 cm with a lateral stem and decurrent gills, overlapping on dead wood ([First Nature](https://www.first-nature.com/fungi/pleurotus-ostreatus.php)) | Same geometry as a bracket: merged as a Bracket colour set with gills underneath |
| Puffballs | Giant puffball *Calvatia gigantea* 10 to 80 cm, a lumpy ball with no stem ([First Nature](https://www.first-nature.com/fungi/calvatia-gigantea.php)); common puffball *Lycoperdon perlatum* pear-shaped, covered in pyramidal warts, a pore at the top ([First Nature](https://www.first-nature.com/fungi/lycoperdon-perlatum.php)) | Yes: a ball or a pear with no cap |
| Morel, *Morchella* | A conical cap of pits and ridges like a honeycomb, ridges vertical in black morels; cap 2.5 to 6 in tall on a stalk 1 to 2 in; hollow ([Missouri Department of Conservation](https://mdc.mo.gov/discover-nature/field-guide/yellow-morel-common-morel)) | Yes, once the pits can be drawn (cap about 6 cells across) |
| Honey fungus, *Armillaria mellea* | Caps 5 to 15 cm, honey-coloured, with a ring; "vast swarms of overlapping fruitbodies" on stumps ([First Nature](https://www.first-nature.com/fungi/armillaria-mellea.php)) | Only as a cluster: merged as a habit and colour set of Field mushroom |
| Field and button mushroom, *Agaricus bisporus* | Cap hemispherical then flat, 5 to 10 cm; stem 3 to 6 cm by 1.5 to 2 cm with a thin ring; gills pink then brown ([First Nature](https://www.first-nature.com/fungi/agaricus-bisporus.php)) | The generic toadstool; kept as Field mushroom |
| Fairy ring, *Marasmius oreades* | Small tan caps 2 to 5 cm in near-perfect circles ([First Nature](https://www.first-nature.com/fungi/marasmius-oreades.php)); rings grow outwards up to about 20 cm a year and can exceed 10 m ([Utah State University](https://artsci.usu.edu/herbarium/activities_fun-stuff/fun-facts-about-fungi/fairy-rings.php)) | A habit, not a form: any kind can grow in a ring |
| Bonnet, *Mycena galericulata* | Conical caps 2.5 to 6 cm on stems 3 to 8 mm thick ([First Nature](https://www.first-nature.com/fungi/mycena-galericulata.php)) | Dropped: a small bell on a stem under one cell thick at true proportion; at brick scale it is a small ink cap |
| Stinkhorn, *Phallus impudicus* | A white stem 15 to 25 cm with a dark slimy honeycomb head ([First Nature](https://www.first-nature.com/fungi/phallus-impudicus.php)) | Dropped: at small sizes it is a morel on a tall stalk, and its likeness is unwanted in a game build |

Nine kinds are proposed: Fly agaric, Porcini, Parasol, Shaggy ink cap,
Chanterelle, Field mushroom, Morel, Puffball and Bracket. Clusters, troops
and fairy rings are a habit any of the eight non-bracket kinds can take.

Gill counts have no standard figure. Short gills that do not reach the
stem are lamellulae ([Lamella](https://en.wikipedia.org/wiki/Lamella_(mycology))),
and *Mycena galericulata* has them in three or four lengths (First Nature,
above). Mycology glossaries describe a 2:1 arrangement (one short gill
between each pair of full ones) and a 4:1 arrangement (MushroomTheJournal
glossary, seen as search snippets only; the site did not load). The design
below derives the counts from the space the bricks give, which yields the
same series.

The fly agaric's red cap with white spots is the stock storybook
toadstool ([Trees for Life](https://treesforlife.org.uk/forest/mythology-folklore/fly-agaric/),
seen as a search snippet). No authoritative source was found on how giant
mushrooms are conventionally drawn, so the giant sizes below follow the
real anatomy scaled up, with extra detail where the size gives room.

### 3.2 Data model

The fungi are rows of `KINDS` in category `Fungi`, with the four generic
settings labelled per kind. Bend is the growth stage for every agaric, so
one slider runs from egg or button to open and old.

| Kind (save word) | Usual height, spread | Count | Fullness | Bend | Extras |
|---|---|---|---|---|---|
| Fly agaric (`flyagaric`) | 30, 14 | how many | warts | stage: egg, button, convex, flat | none |
| Porcini (`porcini`) | 24, 14 | how many | net on the stem | stage | none |
| Parasol (`parasol`) | 40, 18 | how many | scales | stage: drumstick to flat | none |
| Shaggy ink cap (`inkcap`) | 30, 6 | how many | shagginess | stage: closed bell to inked | none |
| Chanterelle (`chanterelle`) | 12, 8 | how many | depth of the false gills | waviness of the margin | none |
| Field mushroom (`mushroom`) | 14, 8 | how many | scales | stage | none |
| Morel (`morel`) | 20, 6 | how many | pit depth | black (vertical ridges) or yellow | half-free cap |
| Puffball (`puffball`) | 20, 12 | how many | warts | ball (0) to pear (100) | ripe: cracked skin, or a pore |
| Bracket (`bracket`) | 30, 16 | tiers, 1 to 12 | thickness (thin shelf to hoof) | waviness of the edge | on a stump (unticked: against the high y side of its box, to stand on a tree) |

The habit needs a setting of its own, since Count says how many and not
how they stand. Following the `bloom` line, which was given a line of its
own rather than more values on `tree`, it is a short line:

```rust
// proposed: core/src/tree/fungus.rs
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Habit { #[default] Single, Troop, Clump, Ring }

#[derive(Clone, Copy, Debug, PartialEq, Default)]
pub struct Fungus {
    pub habit: Habit,
    // (bracket ignores it: its tiers are its count)
}
// saved as `fungus = troop`; a save with no such line is Single
```

`Tree` gains `pub fungus: Fungus`. Spread is the size of one cap for
Single, and how far the group reaches for the other habits.

Colour numbers, reusing the tree's eight: `TRUNK` the stipe, `LEAF` the
cap, `LEAF_DARK` scales and the cap's centre, `LEAF_LIGHT` the lit top,
`TOP` warts and wool, `EXTRA` gills or pores, `STAR` the ring and volva,
`LIMB` ink and spore dust. A brick's number names its part and each colour
set maps parts to colours, so a fungus takes any set written for the
plants' eight numbers.

### 3.3 Algorithm

#### 3.3.1 The cap and stipe as one profile

A single upright mushroom is rotationally symmetric apart from its gills,
warts and scales. Its body is therefore a profile spun about its axis,
fitted by the Revolve fitter ([fit_lathe.rs](../../core/src/fit_lathe.rs),
`fit_lathe` with a `Lathe` whose `section` is the profile). That fitter
lays sloped rings with whole faces, where a cell-by-cell fit of a dome
leaves steps; a mushroom cap is the case it was written for.

The profile in the half-plane of distance $`r`$ from the axis and height
$`z`$ is the union of a stipe and a cap. The cap's top is a superellipse,

```math
z_{\mathrm{top}}(r) = z_m + H\left(1 - \left(\frac{r}{R}\right)^{\alpha}\right)^{1/\beta}
```

with $`R`$ the cap radius, $`H`$ its height above the margin $`z_m`$, and
$`\alpha`$, $`\beta`$ setting how domed or flat it is. Its underside rises
from the margin to the stipe. The stage (bend) moves the numbers:

| Kind | Egg or button | Open | Old |
|---|---|---|---|
| Fly agaric | a closed ellipsoid, white, warted all over, sitting in its volva | $`H = 0.45R`$, domed ($`\alpha = 2`$) | $`H = 0.15R`$, flat, margin a cell upturned |
| Porcini | a squat bun on a barrel stem | $`H = 0.5R`$, thick flesh, flat pore face | margin rolled out |
| Parasol | a ball on the stem (drumstick) | flat disc $`H = 0.12R`$ with an umbo ($`r < 0.15R`$ raised 0.1R) | the same, edges ragged |
| Shaggy ink cap | closed ellipsoid twice as tall as wide | a bell with its lower edge free of the stem | the lower fraction of the bell eaten away and `LIMB` black |
| Field mushroom | hemisphere, margin touching the stem | convex | flat |
| Chanterelle | (no stage) | funnel: centre depressed, $`z_{\mathrm{top}}`$ rising with $`r`$; margin waved by $`R(\theta) = R(1 + w\sin(m\theta + \phi))`$, $`m`$ 5 to 9 | | 
| Morel | (no stage) | a cone or egg 2 to 3 times as tall as its stalk | |
| Puffball | (no stage) | a slightly flattened ball, or a pear narrowing to a stem-like base | |

The stipe's radius follows the kind: a parasol's about 0.06 of the cap
width with a bulb at its foot; a porcini's a third to a half of the cap
width, widest low down (a club); the others about 0.15 to 0.25. A ring is
a short downward-flaring frustum on the stipe at 0.6 to 0.8 of its height,
a cell thick; a fly agaric's volva is a bulb with one or two rings of
`STAR` scale blobs round its top.

A mushroom that leans (a clump's outer members, a chanterelle's curved
stem) cannot be spun about an upright axis. It is grown instead from the
plant parts (`Shape::Cone` for the stipe, a stack of cones following the
same profile for the cap) and fitted cell by cell. The rule is: axis within
three degrees of upright and on the half-cell grid (which `fit_lathe`
requires) uses the lathe; anything else uses parts.

#### 3.3.2 Gills

Gills are seen from below, so they matter at large sizes and in giant
mushrooms. A gill is a radial sheet one cell thick: a chain of
`Shape::Cone` of radius 0.6 under the cap, from just outside the stipe to
half a cell inside the margin, its depth 0.15 to 0.25 of $`R`$. A gill one
cell thick with a one-cell gap is the closest spacing bricks can show, so
the spacing at the margin is $`s = 2`$ cells and the margin holds

```math
N = \left\lfloor \frac{2\pi R}{s} \right\rfloor
```

gills. Only $`N_{\mathrm{full}} = \lfloor 2\pi (r_s + 1)/s \rfloor`$ fit
round the stipe of radius $`r_s`$, so the rest are lamellulae, in

```math
k = \min\left(3, \left\lceil \log_2 \frac{N}{N_{\mathrm{full}}} \right\rceil\right)
```

series: the full gills, then one short gill between each pair from half
way out (2:1), then quarter-length ones between those (4:1), and an
eighth series on the largest caps. For example, a cap of radius 30 on a
stipe of radius 6 has $`N = 94`$ and $`N_{\mathrm{full}} = 21`$, so
$`k = 3`$. Gills are free of the stipe by one cell in the fly agaric and
parasol, run down it in the oyster colour set of Bracket and in the
chanterelle (whose false gills fork once or twice towards the margin, a
fork wherever the spacing passes 3 cells), and are replaced by a flat
`EXTRA` pore face on porcini, puffball-free brackets and the bracket's
pore underside.

The gills are fitted with the volume fitter into the cells the lathe did
not fill. This is the arrangement [pots.rs](../../core/src/furniture/pots.rs)
`grow` uses for a plant in its pot: the exact part is laid first, and the
fitted part's distance is made positive wherever an exact brick lies.

#### 3.3.3 Warts, scales and pits

- Fly agaric warts. Points on the cap's surface by Vogel's model in
  its own $`(r, \theta)`$, with spacing growing from the centre, and a
  random fraction left out by fullness (rain washes warts off). Each wart
  is a `TOP` blob from radius 0.6 (colour only) up to a pyramid-like cone
  2 to 4 cells high on giant caps (First Nature describes them as
  pointed).
- Parasol scales. The centre is solid `LEAF_DARK`; outside it,
  concentric rings of small raised patches whose spacing grows outwards.
  The stipe's snakeskin is bands of `LEAF_DARK` with a zigzag edge, by a
  shade rule on height and angle.
- Ink cap scales. Rows of small cones curling outwards and down,
  rows offset by half a scale, on the bell.
- Morel pits. Seed points scattered over the cone's unrolled surface
  about 3 to 5 cells apart (the scattering of `pattern::scatter`); a point
  of the surface is a ridge where its distances to the nearest and the
  second nearest seed differ by under 0.6 of a cell, and a pit otherwise.
  Pits are sunk one cell; ridges are a lighter tone. The black morel
  stretches the seeds 1.6 times along the cone, so the ridges run up it.
- Giant puffball skin. When ripe, the same scattering draws cracks
  (`LEAF_DARK`) over the upper half.
- Porcini net. The ridge rule again on the upper stipe, at 2 to 3
  cells.

#### 3.3.4 Brackets

A shelf is half a disc in plan, reaching $`R`$ out from the host's face,
its thickness

```math
t(\rho) = T \left(1 - \frac{\rho}{R}\right)^{0.7}
```

at distance $`\rho`$ from the face, so it is thick where it attaches and
thin at its edge (fullness raises $`T`$ from a thin shelf to the hoof
fungus, which is about half as deep as it is wide). Its top is banded in
growth zones of alternating tones, with one-cell ridges between zones on
large shelves; its underside is a flat `EXTRA` pore face, or radial gills
in the oyster set. Tiers stack upwards 0.6 to 0.9 of a shelf's
attachment thickness apart, each offset sideways and slightly smaller. On
a stump, the host is a short eight-sided trunk built by `Grown::trunk`;
otherwise the shelves stand against the high y side of their box, as the
trellis and a sconce do, so the player can set them on any tree.

#### 3.3.5 Habit

- Troop. Count mushrooms scattered within the spread by
  `tree::vogel` with jitter, of sizes 0.5 to 1.0 and stages that vary
  about the slider's value, so a troop has buttons beside open caps.
- Clump. A shared base blob; stipes leave it leaning outwards and curve
  upright, caps overlapping (honey fungus in its colour set). Members other
  than the centre lean, so they use parts and not the lathe.
- Ring. Count mushrooms on a circle of radius equal to the spread, at
  even angles with jitter of a fifth of the spacing and radial jitter of
  1.5 cells. Darkened grass along the ring is the Landscape's to draw if a
  ring stands on a lawn (part 5, question 5.7.3).

#### 3.3.6 Giant mushrooms

A giant mushroom is any fungus kind built large: nothing separate is
switched on, and the detail table in 3.5 adds what the size has room for.
Two things change with size in particular. The cap's flesh is thick and a
lathe-fitted cap is mostly interior cubes, so above a cap radius of 40 the
cap is built as a shell three cells thick over a hollow, which keeps the
brick count in proportion to the surface rather than the volume. And the
warts, ring hem and gill edges gain shape: a wart becomes a faceted cone,
the ring a skirt with folds (its lower edge modulated by
$`\sin(m\theta)`$), and gill edges a gentle wave.

#### 3.3.7 Round and pole bricks

A parasol's stem at true proportion is a `Pole`: a thin tall cylinder is
what that piece is. A field mushroom's or a fairy-ring mushroom's stem of
radius 1 to 2 is a stack of `Round` pieces, and a cap under 6 cells across
can be a `Round` plate on it. These are placed where the builder knows the
stem's axis and radius, and fall back to the lathe when the pieces are not
available.

### 3.4 Existing modules to reuse

| What | Where |
|---|---|
| Spun profiles | `fit_lathe::fit_lathe`, `fit_lathe::Lathe`, as `spec::turned` calls it for the Revolve form ([spec.rs](../../core/src/spec.rs)); the Revolve form lays out both `short_sides` ways and keeps the closer, and a cap should do the same |
| Exact part first, fitted part around it | `pots::grow` ([pots.rs](../../core/src/furniture/pots.rs)) |
| Parts, fitting, colouring | `Grown`, `Shape`, `Model`, `Model::colour`, `fit_volume::fit_volume` |
| Even placement | `tree::vogel`, `pattern::scatter` ([pattern.rs](../../core/src/pattern.rs)) |
| Ridges between scattered points | the cobblestone layout in `pattern.rs` and its docs (docs/algorithm.md, "Cobblestone: one point to a square") |
| Host trunk for brackets | `Grown::trunk` |
| Shade rules by kind | `Model::shade` |

### 3.5 How detail scales with size

By cap radius $`R`$ in cells (for the puffball, its radius; for the
bracket, its reach from the host).

| $`R`$ | Cap and stem | Underside | Surface |
|---|---|---|---|
| under 4 | lathe dome or disc; stem a `Round` stack or one-cell pole | solid, `EXTRA` coloured | warts and scales as colour dots |
| 4 to 10 | full profile; ring as a one-cell flange; volva bulb | underside recessed one cell; gills as radial colour stripes | warts as one-cell bumps; morel pits from $`R \ge 3`$ (cap 6 across) |
| 10 to 25 | ring with thickness; bulb with scale rings | real gills, full ones only, or 2:1 | warts as blobs; parasol scale rings; snakeskin bands |
| 25 to 40 | margin curl and waviness | gills with lamellulae to 4:1 | faceted warts; porcini net; growth ridges on brackets |
| 40 and over (house scale, about 120 cells tall and up) | cap built as a shell; ring with a folded hem | lamellulae to 8:1; wavy gill edges | warts 2 to 4 cells tall; fibrous streaks on the stem by value noise |

### 3.6 Tests

| Test | What fails it |
|---|---|
| `gills_are_spaced_by_bricks_and_shortened_in_series` | at $`R \ge 10`$, the count of separate gill runs crossing a circle just inside the margin differing from $`N`$ by more than 5%, or the count at the stipe from $`N_{\mathrm{full}}`$; a ratio $`N/N_{\mathrm{full}}`$ above $`2^k`$ |
| `the_underside_can_be_seen` | from below, under half the underside's cells shaded `EXTRA` at $`R \ge 10`$ |
| `a_fly_agaric_has_warts_a_ring_and_a_volva` | no `TOP` cells on the cap at fullness 50; the slice at the ring's height not wider than the stipe by a cell; no bulb wider than the stipe at the foot |
| `the_stage_slider_opens_the_cap` | cap height over cap radius not falling as bend rises from 0 to 100, for every agaric |
| `porcini_has_a_fat_stem_and_no_gills` | stipe width under 0.33 of the cap width; any gill part |
| `a_parasol_stem_is_thin_and_tall` | stipe width over 0.1 of the cap width |
| `a_bracket_is_flat_against_its_host` | without a stump, any brick behind the high y face of its box, or under 80% of the shelf's attachment face touching it |
| `a_ring_is_a_ring` | members' distances from the habit's centre varying by more than 2 cells plus the radial jitter |
| `a_lathe_cap_has_no_steps_where_a_fitted_one_would` | the upright single mushroom built with no sloped bricks on its cap where $`R \ge 6`$ |
| `the_same_seed_is_the_same_mushroom` | bricks differing between runs or thread counts |
| `a_giant_mushroom_builds_in_two_seconds` | a fly agaric 250 cells tall over 2 s in release, or over 150,000 bricks |

### 3.7 Open questions

1. Giant mushrooms as houses: at house scale, should a hollow stipe with a
   door and round windows be an option (a fantasy mushroom house), or are
   giant mushrooms always solid scenery?
2. Should fungi be planted by the Landscape's Randomize (a fairy ring on a
   lawn, a few toadstools under the trees), and in which seasons?
3. Is dropping the stinkhorn and the bonnet acceptable?

---

## Part 4. The potted move

### 4.1 Research summary

The four plants in pots live in two files and are threaded through
furniture in several places. The inventory below lists every place.

| Where | What it holds |
|---|---|
| [furniture/pots.rs](../../core/src/furniture/pots.rs) (293 lines) | `potted`, `basket`, `window_box`, `pot` (four pot shapes), `grow` (fits a plant in the pot's box, keeping out of the pot's bricks), `plant_of`, `plant_colour`; colour numbers `POT`, `RIM`, `SOIL`, `STEM`, `LEAF`, `LEAF_DARK`, `FLOWER`, `FLOWER_TOO`; `PLANTS` (11 plants); `MOST_PLANT` |
| [furniture/trellis.rs](../../core/src/furniture/trellis.rs) (209 lines) | `trellis` (planter, lattice of three shapes), `climb`; `CLIMBERS` |
| [furniture.rs](../../core/src/furniture.rs) | `Kind::{Potted, Basket, WindowBox, Trellis}` and their `KINDS` rows; the `GROUPS` row "Plants in pots"; `Furniture::of` (a trellis's `books` is its coverage, 60); `Furniture::planted`; `Furniture::colours` (five `"<style> pots"` sets); `usual_size` rows; the `Model::new` dispatch; `pub use pots::{FLOWER, FLOWER_TOO, LEAF, LEAF_DARK, PLANTS}` and `pub use trellis::CLIMBERS`; `mask_of` and `shared`, which the trellis and window box call |
| [furniture/parts.rs](../../core/src/furniture/parts.rs) | `Room`, `centred`, `octagon`, `ring`, `share`, used by both files |
| [furniture/style.rs](../../core/src/furniture/style.rs) | the settings rows for the four kinds (`PLANT`, `POT_HEIGHT`, `WALKED`, the Pot choice with `BY_STYLE`, the trellis's Lattice, slats, Climber and Coverage); the style picks the pot when Pot is 0 (`r.set.style` in `pots::potted`) |
| [furniture/tests_kinds.rs](../../core/src/furniture/tests_kinds.rs) | the `planted()` exemption from the walk-through setting test, and the size table |
| [editor/src/brz.rs](../../editor/src/brz.rs) `furniture_stuff` | leaves and flowers written with collision off when `extra` is ticked |
| [editor/src/paint.rs](../../editor/src/paint.rs) | the five pots palettes and their names in `furniture_palette_names` |
| [editor/src/help.json](../../editor/src/help.json) | the potted, basket, windowbox and trellis lines of `furniture_choice`, `furniture_count`, `furniture_extra`, `furniture_second`, `furniture_seed`, and `furniture_cover` |
| [editor/src/mcp_tools.json](../../editor/src/mcp_tools.json) | the kinds sentence of `furniture` and the meanings of `count`, `choice`, `second` for pots and the trellis |
| [core/src/report.rs](../../core/src/report.rs) | the `furniture` line, which carries the pot's settings in `count`, `choice`, `second`, `books` and `extra` |

The plant inside a pot is already a Plant: `pots::grow` builds it with
`tree::Model::new` and fits it with `fit_volume`. The move puts the
container next to the plant code that already does most of the work.

The removals blueprint (docs/plan/removals.md, 2.3) deletes furniture
styles in phase 2, so by phase 5 `r.set.style` is gone and a Pot of 0
means "the seed picks".

### 4.2 Data model

The four kinds become plant kinds in category `Potted`, keeping their save
words (`potted`, `basket`, `windowbox`, `trellis`) and their titles
("Potted plant", "Hanging basket", "Window box", "Trellis"; the user asked
that the trellis keep its name). Their own settings, which today are
packed into the furniture's `count`, `choice`, `second`, `books` and
`extra`, get named fields:

```rust
// proposed: core/src/tree/potted.rs
#[derive(Clone, Copy, Debug, PartialEq, Default)]
pub struct Pot {
    /// 0 the seed picks; 1 terracotta, 2 glazed, 3 square planter, 4 tall planter
    pub shape: u8,
    /// 0 the seed picks; otherwise a place in `PLANTS`, from 1
    pub plant: u8,
    /// the pot's height in tenths of the whole, 0 for the usual
    pub height: u8,
    /// a trellis: 0 the seed picks; 1 square, 2 diamond, 3 arched
    pub lattice: u8,
    /// a trellis: microbricks between slats, 0 for a seventh of its width
    pub slats: u8,
    /// a trellis: 0 the seed picks; otherwise a place in `CLIMBERS`, from 1
    pub climber: u8,
    /// a trellis: how much of it the climber covers, 0 to 100
    pub cover: u8,
}
// saved as its own line, `pot = shape,plant,height,lattice,slats,climber,cover`
```

`Tree` gains `pub pot: Pot`. Walk-through needs no field: a plant's
"Leaves can be walked through in the game" is already `spec.tube`
(panel.rs, `leaves_passable`), and the potted kinds use it.

Size. A Furniture form fills a box of `radius` and `stretch` about its
middle point; a Plant form stands on its foot point with height `rise`
and spread `radius`. A potted plant takes the Plant form's meaning: the
point is the middle of the box's floor, `rise` its height, `radius` half
its depth, and `stretch.x` its width over its depth, as a hedge with one
point uses `stretch.x` for its length today (the `tree` text in
`mcp_tools.json`). The box is then the same box the furniture code laid
out in, so `pots.rs` and `trellis.rs` keep their geometry. `turned` turns
it as before; a trellis and its front keep their sides.

`PLANTS` gains String of pearls (for the basket) and a few succulents for
the pot (Barrel, Pincushion, Echeveria, Aloe, Jade plant), each added at
the end of the list so that a saved plant number still names the same
plant.

### 4.3 Steps

1. Move `furniture/pots.rs` to `tree/potted.rs` and `furniture/trellis.rs`
   to `tree/trellis.rs`, keeping the code. Make `furniture::parts` and
   `furniture::{mask_of, shared}` `pub(crate)` and import them; they are
   layout tools and not furniture.
2. Split `parts::Room` into the layout state (`lay`, `lo`, `hi`, `slopes`,
   `grown` and the methods `block`, `sloped`, `size`) and the furniture
   settings. Pots and the trellis take the layout state, the `Pot`
   settings, the seed and the plant kind; `r.set.more` becomes a number
   from the seed as `Set` makes it today. `plant_of` matches the plant
   kind, not `furniture::Kind`.
3. Add the four kinds to `tree::Kind` and `KINDS` (part 1), with
   `usual_size` taken from the furniture sizes (Potted 46 tall and 13 in
   spread, Basket 44 and 14, Window box 26 and 7 with stretch 3.7,
   Trellis 56 and 5 with stretch 3.6).
4. In `spec::solid_as_made` (the `Form::Tree` arm), send the potted kinds to a
   laid-out solid built by the moved code, as furniture is laid out today
   and not fitted as a whole; `spec::plant` returns `None` for them, as it
   does for grass.
5. Remove the four kinds from `furniture::Kind`, `KINDS`, `GROUPS`,
   `usual_size`, the settings table, `Furniture::of`, `planted`,
   `colours`, and the dispatch.
6. In `brz.rs`, move the planted branch of `furniture_stuff` to a potted
   branch of the plant path: leaves and flowers (`LEAF` and above in pot
   numbering) written as walk-through when `spec.tube` is set.
7. In `paint.rs`, replace the five style pots palettes with one `"pots"`
   list (the union, as removals.md 2.3 proposes) keyed under each potted
   kind's word.
8. In the panel, the potted kinds show Pot, Plant, Pot height, and for the
   trellis Lattice, Microbricks between slats, Climber and Coverage, with
   the help lines moved from the furniture entries to `pot_*` entries.
9. The reader maps old saves and the MCP text changes, as 4.3.1 and 4.3.2
   set out.

#### 4.3.1 Old saves

A save names a plant in a pot as `form = furniture` with
`furniture = potted,seed,board,shelves,spacing,bay,plinth,back,moulding,books,style,count,choice,second,extra,shine`.
The `form` line comes before the `furniture` line, so the reader cannot
decide on the first line. `parse_spec` therefore ends with one carry-over
step, run after every line is read:

```rust
// proposed: the last step of report::parse_spec
if spec.form == Form::Furniture && was_potted(furniture_word) {
    spec.form = Form::Tree;
    spec.tree = Tree::of(kind_for(furniture_word));      // potted, basket, windowbox, trellis
    spec.tree.seed = f.seed;
    spec.tree.pot = Pot { shape: f.choice, plant: f.second, height: f.count, lattice: f.choice, slats: f.count, climber: f.second, cover: f.books };
    spec.tube = f.extra;                                   // walk-through
    // the box about its middle becomes the box on its floor
    let (r, s) = (spec.radius, spec.stretch);              // half depth, and width and height over depth
    spec.points[0].z -= r * s.z;                           // the floor's middle
    spec.rise = Some(2.0 * r * s.z);
    spec.stretch = DVec3::new(s.x, 1.0, 1.0);
}
```

For the trellis, `choice` is the lattice, `count` the slats and `second`
the climber; for the others, `choice` the pot, `count` its height and
`second` the plant. The mapping fills only the fields the kind reads.
Colour numbers stay the same (pot numbering), and a save's `paint` line
holds its colours, so the colours carry over unchanged. `spec_text` then
writes only the new form.

#### 4.3.2 MCP

`add_form` and `update_form` refuse `furniture = potted` (and the other
three) with the message "plants in pots are now the Plant form's Potted
category: use form `tree` with `tree = potted` and `pot = shape,plant,height`",
following removals.md 2.7 rule 6 (tools are not lenient; saves are). The
`tree` text lists the potted kinds, and a `pot` setting is documented.

### 4.4 Existing modules to reuse

All of `pots.rs` and `trellis.rs`, moved as they are;
`furniture::parts` (`octagon`, `ring`, `share`, `centred`) and
`furniture::{mask_of, shared}`; `tree::Model` and `fit_volume` for the
plant; `brz::furniture_stuff`'s planted branch for walk-through.

### 4.5 How detail scales with size

Unchanged by the move: the pots' own rules stay (`potted` lays a block
under 5 by 5 by 6, a basket under 7 by 5 by 10 becomes a potted plant, a
window box needs a box twice as wide as deep, a plant is grown no taller
than `MOST_PLANT`, 120 cells). The new succulents in `PLANTS` bring their
own rules (part 2).

### 4.6 Tests

| Test | What fails it |
|---|---|
| `a_potted_plant_is_the_same_bricks_after_the_move` | for each of the four kinds at three seeds, the bricks and colour numbers built as `Form::Tree` differing from those built as `Form::Furniture` before the move (record the bricks' hash from today's code in the test before moving) |
| `an_old_potted_save_opens_as_a_plant` | a saved `form = furniture` with `furniture = potted,...` (and basket, windowbox, trellis, including a 16-value line with a style word) not reading as `Form::Tree` with the right kind, `Pot`, foot, `rise` and `tube` |
| `mcp_refuses_furniture_potted` | the tool path accepting `furniture = potted` |
| `furniture_has_no_planted_kind_left` | any furniture kind for which a plant is grown |
| `pot_plant_numbers_keep_their_plants` | a `PLANTS` entry moved from its place (new plants only at the end) |

### 4.7 Open questions

1. Should Potted also offer a bare pot (no plant), now that it is a plant
   category and not furniture?
2. The trellis is not a pot. It stays in Potted as asked; should the
   category's title say "Potted and trellis" to make that findable?

---

## Part 5. The Landscape form

### 5.1 Research summary

Grass is a `tree::Kind` today but is built by its own code: a height field
laid out tile by tile ([grass.rs](../../core/src/grass.rs), `Model::new`),
with no fitting. `spec::solid_as_made` sends `Kind::Grass` to `Solid::Grass`
before anything a plant does. Its settings are packed into fields that
other forms use for other things:

| Setting | Field today | Where read |
|---|---|---|
| Blade density | `tree.fullness` | `grass::Model::laid` (`gap`) |
| Lean | `tree.bend` | the same |
| Water below the lawn | `tree.count` | `spec::tree_lay` (`water`), `land::settings` |
| Cliffs | `tree.baubles` | `spec::tree_lay` (`cliffs`) |
| Raised ponds, streams and falls | `spec.tube` | `spec::tree_lay` (`levels`) |
| Reeds round the water | `spec.depth` (minus one) | `spec::tree_lay` (`reeds`) |
| Frozen pond | `spec.fill` | `brz.rs` |
| Blades walked through | `!tree.extras` | `brz.rs` |
| Sharp corners at its dots | `spec.protrude` | `spec::tree_lay` |
| Touches of the brush | `spec.pulls` (`spec::grass_touches`) | `spec::tree_lay` |
| Seed | `tree.seed` | `grass::seed_of` |
| Foliage density, landscape number | `State::foliage`, `State::landscape` (editor, not saved) | `panel::tree`, `State::randomize_lawn` |

Randomize ([grass/land.rs](../../core/src/grass/land.rs), `compose` and
`planting`; [state.rs](../../editor/src/state.rs) `randomize_lawn`)
composes touches of the brush: a raised table with a sharp edge, a pond on
it, a fall over its cliff to a pond below, a river to the low edge, a
tilt, a ridge, mounds and more ponds. It then sets down trees, bushes and
flowers as Plant forms of their own on the lawn's grid, joined to it.

The user's two open requests about Randomize:

1. The waterfall should face the camera. Today the uphill direction is
   `turn`, a number from the seed (`laid_out`), with later tries turning it
   by 2.4 radians. The fall's face looks down the slope, along minus `up`,
   so a camera looking along `up` sees it.
2. Oversized flowers should be scaled down. In `planting` a flower's
   height is $`0.4u`$ times 0.16 to 0.26 (where $`u`$ is the square root of
   the lawn's area) and at least 9, against trees $`0.3u`$ to $`0.5u`$
   tall: on a lawn 180 by 120, flowers 9 to 15 cells and trees 44 to 74. A
   plant is grown no shorter than `LEAST_HEIGHT` (12) and no narrower than
   `LEAST_SPREAD` (3) (`Model::grown`), so a daisy grown 12 tall has a head
   6 cells across: half its height, and a quarter of a small tree's. Real
   flowers are a few hundredths of a tree's height. The floor on head size
   is what makes them look oversized, and shrinking the stems alone cannot
   fix it.

### 5.2 Data model

```rust
// proposed: core/src/spec.rs
pub enum Form { /* ... */ Landscape, /* ... */ }

// proposed: core/src/grass.rs: the settings a Landscape form carries
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Grass {
    pub seed: u64,
    /// how thickly the blades grow, 0 to 100 (was `tree.fullness`)
    pub thick: i32,
    /// how far the blades lean downwind, 0 to 100 (was `tree.bend`)
    pub lean: i32,
    /// how far below the lawn water stands, 0 for none (was `tree.count`)
    pub water: i32,
    /// how readily steep ground is a cliff, 0 to MOST_CLIFFS (was `tree.baubles`)
    pub cliffs: i32,
    /// raised ponds, with streams and falls (was `spec.tube`)
    pub raised: bool,
    /// reeds round the water, 0 to 10 (was `spec.depth - 1`)
    pub reeds: i32,
    /// the ponds frozen (was `spec.fill`)
    pub frozen: bool,
    /// blades written to be walked through (was `!tree.extras`)
    pub passable: bool,
    /// wildflowers among the blades, 0 to 100 (new: see 5.3)
    pub wildflowers: i32,
}
// saved as `grass = seed,thick,lean,water,cliffs,raised,reeds,frozen,passable,wildflowers`
```

`Spec` gains `pub grass: grass::Grass`. The Landscape keeps the geometric
fields every outline form has: `points` (its outline), `closed`,
`protrude` (sharp corners), `pulls` and `pull_reach` (the touches),
`radius` (reach to each side of its line), `rise` (blade length) and
`max_ext`.

What stays shared with Plant:

- `tree::Lay`, `Run`, `Sculpt`, `ground`, `ground_on`, `LEAST_RANGE` and
  `hash`, which the lawn already imports from `tree`. They describe a line
  and the ground under it, not a plant, and could move to a small module of
  their own (`core/src/lay.rs`) in the phase 3 audit; this blueprint does
  not require it.
- The part numbers the lawn borrows (`BED`, `WATER`, `SAND`, `STONE` are
  aliases of tree numbers in [tree.rs](../../core/src/tree.rs)).
- The plants Randomize sets down: they remain Plant forms
  (`State::plant_form`), joined into the lawn.
- `spec::tree_lay` splits into the plant's line (hedge and reeds) and the
  lawn's (outline, touches, water, cliffs).

`Tree::least_height(Grass)` and `usual_size(Grass)` move to `Grass`
(3 cells, and 5 tall by 20 reach).

Editor: `FORMS` gains "Landscape" (its place in the menu is the interface
blueprint's to fix); `State::is_grass` becomes a test of the form; the
grass branches of `panel::tree` become `panel::landscape`, with the
Randomize button, foliage slider and the brush controls. `State::foliage`
and `State::landscape` stay editor state, as now.

Old saves. `form = tree` with `tree = grass,...` is the Landscape. As with
the potted move, the `tube`, `depth` and `fill` lines come before the
`tree` line, so the carry-over runs at the end of `parse_spec`: the form
becomes `Form::Landscape`, `grass` takes `seed`, `fullness`, `bend`,
`count`, `baubles` and `!extras` from the tree line and `tube`, `depth - 1`
and `fill` from the spec, and the reused fields are reset to their
defaults. `spec_text` writes only the new form. The bricks must be the
same before and after (test in 5.6).

MCP. `add_form` gains `form: landscape` with a `grass` setting;
`tree = grass` is refused with a message naming `form: landscape`, as
removals.md 2.7 rule 6 asks. `randomize_lawn` keeps its name and gains two
optional inputs: `facing` (degrees, the direction the waterfall faces;
the editor's current camera heading if not given) and `wildflowers`.

### 5.3 Algorithm

The split is mechanical and changes no bricks; the two requests change
what a Randomize press makes.

#### 5.3.1 The waterfall facing the camera

`compose(lawn, seed)` becomes `compose(lawn, seed, facing)`, where
`facing` is the horizontal direction the camera looks along, in radians,
rounded to whole multiples of 5 degrees so that the same seed and a
slightly moved camera give the same landscape. In `laid_out`, the uphill
direction is that direction itself (so the table is beyond the fall, and
its cliff faces the camera):

```math
\mathrm{turn}_t = \mathrm{facing} + \delta_t, \qquad \delta = (0, +25^\circ, -25^\circ, +50^\circ, -50^\circ, +80^\circ, -80^\circ, 180^\circ, +130^\circ, -130^\circ)
```

for tries $`t = 0`$ to 9, replacing today's seed-chosen `turn` and its
2.4-radian steps. The first tries stay near the camera; the last ones go
round the patch so that a patch with room one way only still gets its
fall. The seed still decides everything else. The editor passes the
heading from its camera ([camera.rs](../../editor/src/camera.rs)); MCP
passes the camera's or the given `facing`. The landscape's toast and
`randomize_lawn` result report the facing used.

This fits the move naturally: Randomize moves to the Landscape panel in
the same phase, and its signature changes once.

#### 5.3.2 Flowers in scale

Two changes, both in `land::planting` and the lawn's blades:

1. Wildflowers in the grass. A flower at lawn scale is one or two cells,
   which no plant can be (`LEAST_SPREAD`) but a blade can: the lawn lays
   each blade as a column a cell wide with a sloped tip (grass.rs, module
   comment). With `wildflowers` above 0, a share of blades in patches
   (value noise over the lawn, `tree::noise`) end in a flower-coloured cell
   in place of their sloped tip, in two or three colours per patch. The
   lawn's colour numbers gain one, `BLOOM`. This puts daisies in a lawn at
   the size a daisy is beside a tree.
2. Fewer and smaller planted flowers. Planted flowers are kept only where
   they can be in scale: a flower kind is planted only when the median
   tree is at least 90 tall (so a 12-cell flower is under a seventh of
   it), its height is set from the trees that were planted, between
   `LEAST_HEIGHT` and 0.15 of the median tree height, and clumps and beds
   are preferred over single tall flowers (sunflower and tulip are only
   planted with trees over 120). Bushes are unchanged.

This also fits the move, since the wildflower setting is one of the
Landscape's own and Randomize sets it. It must be committed separately
from the compatibility changes, because it changes what a given seed
produces; saved landscapes are unaffected, as a save holds its touches and
its plants as forms, not its seed.

### 5.4 Existing modules to reuse

`grass::Model`, `grass::Ground`, `kept`, `land::compose`, `land::planting`,
`land::settings`, `spec::lawn`, `spec::lawn_ground`, `spec::grass_ground`,
`spec::grass_touches`, `State::randomize_lawn`, `State::plant_form`, the
brush (`panel::brush`), `brz.rs`'s lawn path (`grass`, `soft`, `frozen`),
and `tree::noise` for the wildflower patches.

### 5.5 How detail scales with size

Unchanged by the split. Randomize already scales with the patch: the
table is $`0.2u`$ clamped to 11 to 40, the lower pond $`0.17u`$, trees
$`0.3u`$ to $`0.5u`$ clamped to 40 to 130 (land.rs). With the flower rule
above, a patch under about 180 by 180 (median trees under 90) has no
planted flowers, only wildflowers in the grass; larger patches add clumps
and beds.

### 5.6 Tests

| Test | What fails it |
|---|---|
| `a_lawn_saved_as_grass_opens_as_a_landscape_with_the_same_bricks` | a saved `form = tree`, `tree = grass,...` with tube, depth and fill set not reading as `Form::Landscape` with the same `Grass` values, or its bricks (count and hash) differing from today's build of the same save |
| `the_landscape_round_trips` | `spec_text` then `parse_spec` changing any `Grass` field |
| `mcp_refuses_tree_grass` | the tool path accepting `tree = grass` |
| `the_fall_faces_the_camera` | for 20 seeds on a lawn 180 by 120 and four camera headings, a landscape with a fall whose face direction (the mean downhill direction of cells with `falls_from`) is more than 50 degrees from the camera's; a different landscape for the same seed and a heading 2 degrees away |
| `randomize_still_finds_a_fall_when_the_camera_faces_the_narrow_way` | a lawn 60 by 200 with the camera along its short side giving no fall where today's code gives one |
| `planted_flowers_are_in_scale_with_the_trees` | any planted flower taller than 0.15 of the median tree height (or `LEAST_HEIGHT`, whichever is more); any flower planted when the median tree is under 90 |
| `wildflowers_are_one_cell_heads_on_blades` | at `wildflowers` 50, no `BLOOM` cells; any `BLOOM` cell not at the top of a blade column; at 0, any `BLOOM` cell |
| `the_lawn_builds_as_fast_as_before` | the grass timing measured in docs/performance.md rising by more than 10% |

### 5.7 Open questions

1. Should the Landscape's own panel keep "Foliage density" and the
   landscape number as editor state, as now, or save them in the form so a
   reopened landscape knows how it was made?
2. The waterfall faces the camera at the moment Randomize is pressed. If
   the user then orbits, pressing Randomize again composes a new landscape
   for the new view; is that the wanted behaviour, or should "Another
   landscape" keep the first facing?
3. Fungi on lawns (a fairy ring, toadstools under trees): part of
   Randomize, or not (see 3.7.2)?

---

## Part 6. Trunk audit

### 6.1 Research summary

#### 6.1.1 What a trunk's foot should be

Forest mensuration describes a stem as a neiloid at its foot, a paraboloid
in the middle and a cone at the top ([Pukkala, Hanssen and Andreassen,
Silva Fennica 2019](https://silvafennica.fi/article/10187)). The neiloid
foot is the butt swell, and diameter at breast height (1.3 m) is measured
there because the point sits above most of it
([Forest Measurements, Open Oregon](https://openoregon.pressbooks.pub/forestmeasurements/chapter/3-2-determining-tree-diameter/)).

How much wider the foot is can be read from the equations foresters use to
estimate breast-height diameter from a stump. Wharton's equations for
northeastern species, fitted to more than 7,000 trees cut at the usual
one-foot stump height, have the form $`d_{bh} = a + b\,d_{stump}`$ (USDA
Forest Service Research Note NE-322, 1984,
[archive.org](https://www.archive.org/download/predictingdiamet322whar/predictingdiamet322whar.pdf)).
For white oak, $`a = 0.73`$ and $`b = 0.79`$, so a stump of 14.4 inches
(the sample's mean) has a breast-height diameter of 12.1 inches: the stump
is 1.19 times as wide. The note's hardwood group (1.09 + 0.835 times the
stump) gives 1.11 at its mean stump of 17 inches, its softwood group 1.09,
and its worked example (a spruce stump of 14 inches, 12.1 at breast
height) 1.16. A foot about 1.1 to 1.25 times the breast-height width is
therefore what a real trunk has at the bottom foot or so.

A palm is a monocot and does not thicken with age as a broadleaf does; the
coconut's trunk is "slender and slightly swollen at the base"
([World Agroforestry, Cocos nucifera](https://apps.worldagroforestry.org/treedb/AFTPDFS/Cocos_nucifera.PDF)).
None of the sources found describes a swollen foot on the date palm.

For the trees here, a cell is about 15 to 20 cm of a real tree (an oak 110
cells tall standing for one about 20 m), so the stump's foot is the
bottom one or two layers and breast height about seven layers up.

#### 6.1.2 How the trunks are made

| Kind | Trunk code ([tree.rs](../../core/src/tree.rs)) | What widens the foot |
|---|---|---|
| Oak, Beech, Birch, Willow, Scots pine, Cherry | `broadleaf`: `g.trunk(...)` with thickness $`(g + (n - g)\min(z/b, 1))\,(1 + 0.36\,\rho\,e^{-z/f})`$, $`f = 2.2g`$, and buttress cones when $`\rho \ge 0.7`$ (oak 1.0, willow 0.9, cherry 0.8) reaching $`1.55g`$ to $`1.95g`$ out | the flare term, up to 1.36 times; buttress ridges on oak, willow and cherry |
| Pine | `pine`: $`t + (f - t)(1 - z/h)^{0.85} + 0.4f\,e^{-z/1.6f}`$ | 0.4 of the foot's radius, over 1.6 radii of height |
| Palm, Date palm | `palm`: $`s(1 + 0.22(1 - z/z_t)) + 0.75s\,e^{-z/2.4s}`$ | 0.75 of the trunk's radius at the foot: 1.97 times the radius near the top |
| Cypress | `cypress`: one cone from the stem's radius to 0.7 of it | nothing; the trunk is inside the foliage |
| Yucca | `yucca`: one cone from 2.2 to 1.8 | the cone |

`Grown::trunk` rounds every length's size to a whole number of cells and
a half so that the trunk is eight-sided on the lattice. The sizes it can
take are 3, 5, 7, 9 cells across and so on, so one step is two cells of
width, and a thin trunk's foot one step wider than its middle is 1.4 to
1.7 times as wide however small the flare asked for.

#### 6.1.3 Measurements

Each tree kind with a trunk was grown with `Model::new` at three seeds
(1, 2, 3), three sizes (0.6, 1 and 1.5 of its usual height and spread)
and three trunk widths (`girth` 50, 100 and 200): 27 builds per kind,
measured by a throwaway program kept out of the repository. On a layer,
the program takes every cell within 40 of the trunk's axis whose middle is
inside the plant (`Model::eval` below 0) and is not leaf (`Model::shade`),
keeps those joined to the axis cell, and reports their area as the
diameter of a circle of the same area, and their widest span across. Two
layers are compared: the foot (the bottom layer) and mid-trunk, half way
up the clear trunk (to the fork for the broadleaf kinds, read from
`Model::limbs[0]`; 9% of the height for the pine, below its lowest
boughs; 0.45 of the trunk's top for the palms, following the lean; the
stem's top for the yucca).

The cypress is left out of the table: its stem is a plain cone with no
flare in the code, and its lowest layers are inside its foliage, so the
"trunk" the program finds there is part of the leaves.

| Kind | Usual size: foot over mid, area-equivalent (cells) | Usual size: widest foot over mid | All 27 builds: foot over mid | Limit $`L`$ (6.2) | Builds over the limit today | With the proposed fix |
|---|---|---|---|---|---|---|
| Oak | 18.3/13.6 to 18.9/12.8 (1.35 to 1.48) | 23/13 to 25/13 | 1.04 to 2.24 | 1.36 | 19 of 27 | 1 of 27, on the limit (6.3) |
| Beech | 11.1/8.5 (1.31) | 11/9 | 1.00 to 1.36 | 1.39 | 0 | 0 |
| Birch | 3.4/2.5 to 3.4/3.2 (1.06 to 1.36) | 3/3, 3/4 | 0.69 to 1.39 | 1.55 | 0 | 0 |
| Willow | 11.8/8.5 to 12.0/8.5 (1.38 to 1.41) | 13/9 to 15/9 | 1.34 to 2.32 | 1.39 | 19 of 27 | 0 |
| Scots pine | 11.1/6.9 (1.61) | 11/7 | 1.00 to 2.08 | 1.53 | 3 of 27 | 0 |
| Cherry | 7.4/5.8 to 7.7/5.6 (1.28 to 1.46) | 9/5, 9/6 | 1.06 to 1.68 | 1.36 | 8 of 27 | 0 |
| Pine | 8.5/6.9 (1.23) | 9/7 | 1.00 to 2.08 | 1.33 | 0 | 0 |
| Palm | 9.4/6.3 to 9.4/6.4 (1.47 to 1.49) | 9/6 | 1.36 to 1.75 | 1.40 | 20 of 27 | 0 |
| Date palm | 15.3/10.8 to 15.3/11.1 (1.38 to 1.42) | 15/11 | 1.23 to 1.77 | 1.30 | 18 of 27 | 0 |
| Yucca | 4.1/3.4 (1.21) | 5/3 | 1.21 to 1.64 | 1.30 | 0 | 0 |

The kinds that are too wide at the foot are the oak, the willow, the
cherry (by their buttress ridges, which reach almost twice the trunk's
radius out: a widest span 1.8 to 1.9 times mid-trunk at usual size), the
coconut and date palms (by their swollen foot, 1.5 to 1.75 times at the
larger sizes), and the Scots pine at its usual size (by the lattice: a
flare of 18% rounds up to a whole size, 11 cells across against 7). The
ratios of 2 and more at the smallest trunk widths are a lattice effect: a
trunk 3 cells across at mid-height and 5 at its foot.

### 6.2 The rule and its threshold

The foot may be no wider than

```math
w_{\mathrm{foot}} \le \max\left(L\,w_{\mathrm{mid}},\ w_{\mathrm{mid}} + 2.8\right), \qquad L = \frac{1.3}{\sqrt{1 - z_{\mathrm{mid}}/h}}
```

for the area-equivalent diameters, and the widest span at the foot no
more than $`\max(\lceil L_s\,s_{\mathrm{mid}}\rceil, s_{\mathrm{mid}} + 2)`$
with $`L_s = 1.5L/1.3`$ for the kinds with buttress roots (oak, willow,
cherry) and $`L_s = L`$ for the rest.

Each part of it has a reason:

- 1.3 is the stump ratio of 6.1.1 (1.1 to 1.25) with a little room for
  the root collar below stump height.
- $`1/\sqrt{1 - z_{\mathrm{mid}}/h}`$ allows the taper a paraboloid stem
  has between breast height and mid-trunk ($`d^2`$ falling in proportion
  to the height left above): 1.05 for an oak, whose clear trunk is short,
  1.2 for a Scots pine or a birch, whose clear trunk is half the tree.
  Palms do not taper this way, so the coconut palm has $`L = 1.4`$ for
  its slightly swollen base and the date palm and yucca $`L = 1.3`$.
- The allowance of 2.8 cells (2 for spans) is one size of the lattice,
  so a trunk too thin for any flare short of a whole size is not failed
  for the lattice's step.
- The span's 1.5 for buttressed kinds lets ridges show as ridges. It is a
  visual allowance, not a botanical figure: no source found measures
  buttress spread.

### 6.3 The fix

A trial of the fix was applied to a copy of `core` outside the repository
and measured with the same program (the last column of the table). It
changes four things in [tree.rs](../../core/src/tree.rs):

```rust
// proposed, in `broadleaf`: a lower, shorter flare (0.36 to 0.22, and over 1.5 trunk radii, not 2.2)
let flare = girth * 1.5 / tree.stout().max(1.0);
// ... * (1.0 + 0.22 * habit.roots * (-z / flare).exp()) * ...

// proposed, in `broadleaf`: buttress ridges reach 1.1 to 1.25 trunk radii out (was 1.55 to 1.95), and start lower
let far = girth * g.between(1.1, 1.25) * habit.roots;
let high = (girth * g.between(1.6, 2.2) * habit.roots).min(bole * 0.5);

// proposed, in `palm`: the coconut's foot slightly swollen (0.75 to 0.3), the date palm's a near column
let (taper, swell) = if date { (0.1, 0.12) } else { (0.22, 0.3) };
let thick = |z: f64| slim * (1.0 + taper * (1.0 - z / top)) + slim * swell * (-z / (slim * 2.4)).exp();

// proposed, in `Grown::trunk`: the foot at most one lattice size wider than the trunk a little way up,
// and no wider at all where that trunk is five cells or less
let raw = |z: f64| (thick(z) - 0.5).round() + 0.5;
let above = (top * 0.5).min(3.0 * thick(0.0));
let cap = if raw(above) < 2.5 { raw(above) } else { raw(above) + 1.0 };
let size = |z: f64| if z < above { raw(z).min(cap) } else { raw(z) };
```

The number of random draws is unchanged, so every seed grows the same
crown as before; only the trunk's foot and the ridges change. With the
trial applied, 269 of 270 builds are within the rule. The one left, an oak
at half width and 1.5 times its usual size, is 11.6 across against a limit
of 11.6, decided by its buttress ridges; the implementation should either
take the ridges' reach to 1.0 to 1.15 or compare with a tolerance of 0.05
of a cell, and confirm by the test.

The trial was also run against the existing tree tests. 33 pass. One
fails as it should: `a_palm_is_one_unbranched_eight_sided_trunk_and_a_crown_of_fronds`
asserts that the palm's foot is more than 1.4 times as wide as half way
up, which is the swollen foot this fix removes. Its assertion changes to a
foot between 1.1 and 1.4 times as wide. The existing
`a_trunk_widens_to_its_foot_with_no_ledge_and_is_no_wider_than_its_limbs_make_it`
and `a_stem_thins_steadily_from_the_ground_to_past_where_its_limbs_leave`
pass unchanged.

The user should look at the oak and the palm before and after: the oak
keeps visible root ridges, closer in; the palm keeps a slight swelling.

### 6.4 Existing modules to reuse

The test reuses `Model::new`, `Model::eval`, `Model::shade`,
`Model::limbs`, `Tree::has_trunk` and `Tree::usual_size`, and the
existing test helpers `spec` and `reach` in tree.rs's test module.

### 6.5 How detail scales with size

The cap in `Grown::trunk` ties the flare to the lattice: a trunk five
cells or less across a little way up has no flare at all, one of seven to
nine has at most one step (two cells) of flare, and larger trunks have the
flare the formula gives, up to one step above their size three trunk
radii up. Buttress ridges appear only on kinds with $`\rho \ge 0.7`$, as
now.

### 6.6 Tests

The new test measures exactly what the table measures. Over the full
sweep of 270 builds the rule fails 87 today (oak, willow, cherry, Scots
pine, palm and date palm) and one with the fix, the build on the limit.
The test below takes eight of the 27 combinations per kind; on those 72
builds it fails 28 today (oak 7, willow 6, palm 6, date palm 5, Scots pine
2, cherry 2) and none with the trial fix.

```rust
// proposed: in tree.rs's test module
/// The trunk's slice at layer `k`: its cells (inside, not leaf, joined to
/// the axis cell), as (area-equivalent diameter, widest span).
fn slice(tree: &Model, k: i32, axis: (i32, i32)) -> (f64, i32) { /* flood fill within 40 cells, as in 6.1.3 */ }

#[test]
fn no_trunk_is_much_wider_at_its_foot_than_half_way_up() {
    let mut faults = Vec::new();
    for kind in [Kind::Oak, Kind::Beech, Kind::Birch, Kind::Willow, Kind::ScotsPine, Kind::Cherry, Kind::Pine, Kind::Palm, Kind::DatePalm] {
        for (seed, size, girth) in [(1, 1.0, 100), (2, 1.0, 100), (1, 0.6, 50), (2, 1.5, 200), (3, 1.0, 200), (3, 1.5, 50), (1, 0.6, 200), (2, 1.0, 50)] {
            // grow it; find the clear trunk's middle as 6.1.3 says; slice the foot and the middle
            // let (foot, foot_span) = slice(&tree, 0, axis_at(0.5)); let (mid, mid_span) = slice(&tree, z_mid, axis_at(z_mid));
            // let l = limit(kind, z_mid, height);     // 6.2
            // if foot > (l * mid).max(mid + 2.8) || foot_span > ((ls * mid_span as f64).ceil() as i32).max(mid_span + 2) { faults.push(...) }
        }
    }
    assert!(faults.is_empty(), "{} trunks too wide at the foot:\n{}", faults.len(), faults.join("\n"));
}
```

Eight builds per kind keep it to about 72 trees, about 11 seconds in a
release test run at the measured 0.15 s per tree; the combinations include
each kind's usual size and the thinnest and thickest trunks, where today's
failures are. A second, smaller test checks the cypress from its skeleton
rather than its bricks: `limbs[0].radius` must not grow towards the
ground.

Per the development standard, the test is to be seen failing with the
fix reverted before it is trusted (dev-standards.md, "Testing and
bugs"); the measurements above show it would.

### 6.7 Open questions

1. Is the coconut palm's limit of 1.4 right, or should it be held to 1.3
   like every other trunk? The source says "slightly swollen".
2. Should the buttress ridges on the oak, willow and cherry stay at all
   once the flare is smaller, or go, leaving a plain flared foot?

---

## Part 7. The user's small builds: smaller flowers and the climbing vine

**Done in phase 8 (2026-11-18).** The user built three prefabs in the game
as models (`New Examples/`), and asked for flowers at their size and a
climbing vine that grows as theirs does. Each was read from its file brick
by brick and measured by a program; a microbrick is two of the game's
units.

### Smaller flowers from the user's examples

| Prefab | Bricks | Measured |
|---|---|---|
| `Smaller Flowers.brz` | 94: 90 micro wedges (1 to 4 long), 3 `B_Fern`, 1 `B_Small_Flower` | 15 by 21 microbricks and 12 tall over ferns on the ground; ten heads, each one microbrick thick: four 1x1 wedges round a point (two across) or four 1x2 wedges in a pinwheel (three across); leaves as pairs of wedges side by side, two wide, one to four long, slanting up; no stems of microbricks (the fixed bricks and the stacked leaves stand for them). Colours: greens (92, 130, 38) and (83, 108, 50), sepals (124, 164, 64), heads magenta (136, 46, 113) and mauve (113, 69, 102) |
| `Smaller Sunflowers.brz` | 120: 89 micro wedges, 20 microbricks, 5 `B_Fern`, 3 `B_Small_Flower`, 1 `B_Branch` | 24 by 31 and 23 tall; six heads 11 to 23 above the ground, each one microbrick thick facing sideways: a 2x2 brown (124, 85, 53) middle, orange (246, 166, 56) petals above, below and to the sides, paler (251, 191, 85) tips at the corners; leaves as pairs of wedges 3 to 8 long; one green (83, 108, 50); a 1x1x4 microbrick stem at the foot |

Built as `tree::small`: a daisy, daffodil, tulip, peony, petunia or bed
under 20 cells tall, or a sunflower under 32, has stems one cell thick,
leaves two wide and one thick, and heads two or three across and one or
two thick, on the cell lattice so the fitter cuts the slants into wedges,
with a few low leaves at the foot for the fern brick. The flowers stand on
a lattice a head's width and a cell apart. The bed and the sunflower each
have a last colour set in the user's measured colours. These kinds may
now be 6 tall. A plant in a pot is not built small (it was pinned, and a
tulip in a small pot had changed; Part 8 tried it again and kept it so). The landscape's planted flowers, 9 to
20 tall, are now built small too.

### The climbing vine

`Creeping Vine.brz` is 224 fixed bricks, all one green (38, 92, 38): 71
`B_Fern`, 54 `B_2x2F_Octo_Converter_Inv`, 45 `B_Flower`, 26
`B_Small_Flower`, 14 `B_Branch`, 9 `B_1x1F_Octo` and 5 `B_2x2F_Round`. It
is 88 microbricks tall. Measured in tenths of its height, it is one stem at
its foot, 8 by 5 across, widening to 27 by 21 at three tenths and 35 by 59
at four, and 55 by 67 at its widest (seven tenths), drawn in to 35 by 34
at its top. Its spread is 10.6, 16.1 and 19.9 microbricks (one standard
deviation) along its three principal axes, so it is a bush on one stem
more than a flat sheet.

Built as `tree::vine`, the kind `vine` in Potted beside the trellis, grown
as a plant is: shoots that rise, wander and branch within that outline,
stems a microbrick thick, leaves two wide and one thick, small flowers two
across. **Climbs** is a wall just behind its point, on whose face it lies
flat, or a post at its point, round which it winds and leans out; saved
as `vine = wall|post`. Its leaves are written solid in the game:
`spec::plant`, which tells the exporter which bricks are leaves, leaves out
the whole Potted category, and is in `spec.rs`, which was another stream's
to change during this work.

---

## Part 8. Pots that hold their plants, Another on a trellis, the echeveria, and Size

**Done on 2026-11-19**, from four things the user found in the editor.

### 8.1 Flowers past their pot

In Potted, seeds 31, 35 and 36 of a potted plant and 15 and 16 of a
window box had flowers standing out past the pot. The plants were tulips
(31, 35) and daffodils (36 and window box 15), and daisies (window box
16): the user's "pink and yellow flowers", the two colours of the pots'
first set, which tulips' cups and daffodils' trumpets take. Their clumps
are wide for their height (a tulip's leaves arch out, its stems stand
2.7 heads apart).

The cause was the room the plant was given. `furniture::pots::grow`
sized the plant to the piece's whole box and cut it at the box's sides,
and the box is wider than the container: a potted plant's pot is six
tenths of the box's width ("a plant is wider than its pot"), and a window
box's trough seven tenths of its depth. A plant that filled its room
stood two fifths of its width past the pot each side.

`grow` now takes the container's footprint (the pot, the basket's bowl,
or a window box plant's own length of the trough) and sizes the plant to
it, growing it again smaller until its flowers are within the footprint
and the whole of it, leaves and all, within `OVERHANG`, 2 cells, past it
(`Model::flower_bounds`: every part not wood or leaf; a plant with none
is sized by all of it). Two floors stopped that at first, and the plant
was only cut at the rim: a plant in a pot is no less than 12 tall, and a
clump's flowers stand a head apart however small they are (a basket's
26 petunias are 26 heads across). So where growing smaller no longer
brings it nearer, it is grown with fewer, as many as its share of the
room has place for: one tulip in seed 31's pot, one daffodil to each
length of seed 15's trough. Whatever still reaches past is cut off
`OVERHANG` past the footprint: a leaf over the rim, never a flower
beside the pot. A wider pot was the other way, and would have changed
every pot to mend a few plants. No kind is banned.

Building a pot's flowers as the user's small ones (`tree::small`) once
they come out under 20 tall was tried too, since they fit where a
full-size flower's parts two cells thick do not. It was dropped: in a pot
they were brown sticks with a two-cell head on each. At the window box's
least plant, 12 tall with heads 6 across in a trough 10 deep, a petal's
edge may still reach over the rim, within the overhang.

`a_plant_in_a_pot_keeps_to_its_container` (`tree/tests_sized.rs`)
builds each kind in a pot at seeds 0 to 199 (a window box at every fifth
and the user's two) and fails if any cell of the plant is more than 2
past the container's bricks, or if the plant as grown, before the cut,
reaches further: it is sized to the pot, not only cut to it. It failed
before the change, and the second half failed, by up to 14 cells, while
the floors stood.

### 8.2 Another on a trellis

Another took the next seed and nothing else, for every plant. On a
trellis the seed picks the climber's stems, and the lattice only when the
Lattice list is Random, so a trellis with its lattice chosen kept it,
with its slats and its colours, and the lists still said Random when the
seed did choose. Furniture's Another takes the seed's colours with the
seed (`panel::furniture`), which is the mechanism followed here.

Now a new seed on a trellis, by Another or typed, gives that seed's
trellis (`Pot::another_trellis`): the lattice the seed picks, 2 to 5
microbricks between slats, and the pots' set of colours the seed picks,
unless the colours are the player's own. The climber and its coverage
are kept. Every list that is left to the seed (a trellis's Lattice and
Climber, a potted plant's Pot and Plant) shows the pick beside Random
("Random: Diamond"), from `Pot::picked`, which reads the same functions
the pots and trellis are built by (`seed_pot`, `seed_plant`,
`seed_lattice`, `seed_climber`). A diamond lattice with sloped bricks off
is built square; the list shows Square and a line says why.

### 8.3 The echeveria taken out

"They don't show up well in microbrick form." Its code (`echeveria` and
its `spoons`), its colours and its help lines are gone. A save naming it
opens as the **aloe**, through `tree::RETIRED`, with its count held to
the aloe's 8 to 40. The aloe and not the agave: the aloe is a rosette of
fleshy leaves of a pot plant's size, 30 tall to the agave's 40 and the
echeveria's 10, and its zebra haworthia colours are a small rosette; the
agave is a large garden plant. MCP refuses `echeveria`, naming `aloe` and
the cacti and succulents kept.

### 8.4 Size

The user: "Size scales everything, keep Width and Height. The other
settings are updated in sync with this one." Size is the first slider of
every plant's settings, in every category. It reads as a percentage of
the height the kind starts at, and moving it rewrites each length
(`tree::resized`): height, spread or a pot's width and depth, a hedge's
or reeds' line, a trellis's microbricks between slats. Counts and
percentages are kept, so the plant keeps its proportions. A drag scales
from the plant as the drag found it, which egui keeps for the drag. Each
length is held at its own least and most (a height's least, the sliders'
most); one that is held is said under Size.

Two other designs were weighed: a percentage that sprang back to 100%
after each drag, which shows nothing once let go, and the plant's height,
which is the Height slider's number already.

A plant in a pot is held where it is still built as itself
(`tree::least_box`: a trellis under 6 deep loses its lattice, a basket
under 7 wide is built as a potted plant), and the pot panel now says what
is built when its Width, Depth or Height is under that.

`size_scales_a_plants_box_and_keeps_its_ratios` builds a plant of each
category, a hedge on its line and a trellis with its slats set, at 100%,
75% and 200% (a fungus, at its least height already, at 150% and 200%),
and checks that its bricks' box (a pot's container's) scales by the
factor within a fifth or 2 cells, that its spread over its height, its
stretch, its counts and its percentages are kept, and that a held
setting is reported.
