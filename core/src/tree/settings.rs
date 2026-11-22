//! The Plant's settings, each written once (see [`crate::settings`] for
//! what the table becomes, and docs/plan/extending.md for how to add one).
//!
//! A kind starts with its own fullness, count and bend (the `start` of its
//! row of [`PLANTS`]), and its count has a range of its own
//! ([`Tree::count_range`]). Those four settings mean something else for
//! each kind (a pine's tiers are a palm's fronds), so they have no label
//! here: the panel names them for each kind, and their help is a line to a
//! kind (`kind: what it does`), as the panel's `for_kind` reads it.
//!
//! The table is the `tree` line of a save. The single flower head, the pot,
//! the trunk of a yucca or an aloe and what a vine climbs are kept with it,
//! in `also`, and are not in it: the flower head and the pot are lines of
//! their own (`bloom` and `pot`, see `report::fields`), and the trunk and
//! the vine's support words of their own (`trunk` and `vine`, see
//! `report::text`). Making them values of the `tree` line would put a
//! rose's tilt after a pine's six decorations; taking them out of [`Tree`]
//! would change every place that builds a plant from one, for nothing a
//! player sees.

use super::*;
use crate::settings::settings;

/// The fewest and most a kind's count may be, from a saguaro's arms (0)
/// to a stand of reeds' stems (120): each kind's own is [`Tree::count_range`].
pub const ANY_COUNT: (i32, i32) = (0, 120);

settings! {
    /// How a tree is grown: the settings a form carries for it. Its height is
    /// the form's `rise` and its spread the form's `radius`.
    #[derive(Clone, Copy, Debug, PartialEq)]
    pub struct Tree, table TreeTable, by Kind in KINDS {
        kind: word(Kind, KINDS) = Kind::Pine, of |k| k => {
            mcp: "which plant, one of `pine` (a spruce, the Christmas tree), `palm` (a coconut palm), `oak`, `beech`, `boxwood` (a dense rounded bush), `hedge` (boxwood clipped to a wall), `hydrangea`, `peony`, `sunflower`, `tulip`, `petunia`, `reeds`, `birch`, `willow` (weeping), `kapok` (with plank buttresses), `banana`, `treefern`, `bamboo`, `liana` (hangs against a trunk, a climber), `monstera`, `elephantear`, `hibiscus`, `birdofparadise`, `heliconia`, `orchid` (clings to a trunk), `datepalm`, `scotspine`, `cypress`, `yucca`, `daisy`, `daffodil`, `bed` (mixed flowers), `cherry` (a Japanese cherry in blossom), `flower` (a single flower head with no plant under it: see `bloom`); the cacti and succulents `saguaro`, `organpipe`, `barrel`, `candelabra` (a candelabra euphorbia), `pricklypear`, `agave` and `aloe`; the fungi `flyagaric`, `porcini`, `chanterelle` and `bracket`; `vine`, a climbing vine up a wall or round a post (see `vine`); and in pots, `potted` (a plant in a pot), `basket` (a hanging one), `windowbox` and `trellis` (in a planter, with a climber), whose pot is the `pot` setting. Each kind is in a category, which follows from it and is never sent: tree, flower, bush (reeds among them), potted, cacti and succulents (the yucca among them), fungi, or climbers (the climbing vine and the liana)",
        }
        /// which tree of its kind: any number, each a different one
        seed: seed = 1 => {
            help: "Which plant of its kind. Each whole number is a different one. On a trellis, a new seed also picks a new lattice, slat spacing and set of colours, unless the colours are your own.",
            mcp: "any whole number, each a different plant of the kind",
        }
        /// 0 to 100. A pine: how many boughs and how wide their sprays. A palm:
        /// how long its leaflets. An oak: how large its masses of leaves.
        fullness: whole(0, 100) = Kind::Pine.plant().start.0, of |k| k.plant().start.0 => {
            help: "pine: How many boughs it has and how wide their sprays are.\npalm, datepalm: How long its leaflets are.\noak, beech, birch: How large its masses of leaves are.\nwillow: How large its masses of leaves are and how thick its hanging curtains.\ncherry: How thick its blossom is.\nscotspine: How large its plates of needles are.\nboxwood, hedge, cypress: How thick its canopy is.\npeony: How many petals and leaves it has.\nsunflower: How large its petals and leaves are.\ntulip: How large its leaves are.\nhydrangea, petunia, reeds, daisy, daffodil, bed: How leafy it is.\nyucca: How wide its blades are.\nflower: How many petals it has, 10 to 30 for a rose, 14 to 36 for a water lily, and 13, 21 or 34 rays in each row of a gerbera.\nsaguaro, organpipe: How long its spines are, on a large one.\nbarrel: How long its hooked spines are.\ncandelabra: How thick its branches are.\npricklypear: How large its pads are.\nagave, aloe: How wide its leaves are.\nflyagaric: How many white warts are left on its cap.\nporcini: Not used.\nchanterelle: How deep its false gills run.\nbracket: How thick its shelves are, from a thin shelf to a hoof.\nvine: How leafy it is.\nkapok: How large its masses of leaves are.\nbanana, birdofparadise, heliconia: How broad its leaves are.\ntreefern: How long its leaflets are.\nbamboo, hibiscus, liana: How leafy it is.\nmonstera, elephantear: How large its leaves are.\norchid: How long its leaves are.",
            mcp: "foliage, petals or leaves",
        }
        /// A pine: how many tiers of boughs. A palm: how many fronds. An oak:
        /// how many limbs its trunk divides into. Each kind's range is its own.
        count: whole(ANY_COUNT.0, ANY_COUNT.1) = Kind::Pine.plant().start.1, of |k| k.plant().start.1, clamp |t| { let (least, most) = Tree::count_range(t.kind); t.count.clamp(least, most) } => {
            help: "pine: How many tiers of boughs the tree has.\npalm, datepalm: How many fronds are in its crown.\noak: How many limbs its trunk divides into.\nbeech, birch, willow, scotspine, cherry: How many main limbs leave its stem.\nboxwood: How many stems it stands on.\nhedge: How many plants stand along it.\npeony: How many stems stand in the clump, each with one bloom.\nsunflower, tulip, daisy, daffodil: How many flowers stand in the clump.\nhydrangea: How many flower heads it carries.\npetunia: How many flowers it has.\nreeds: How many stems stand in it.\nyucca: How many blades are in its rosette.\nbed: How many flowers stand in the bed.\ncypress: A cypress has nothing to count.\nflower: A single flower has nothing to count.\nsaguaro: How many arms it has.\norganpipe: How many stems rise from its base.\nbarrel: How many ribs it has, as many as its girth can show.\ncandelabra: How many branches it has.\npricklypear: How many pads it has.\nagave, aloe: How many leaves are in its rosette.\nflyagaric, porcini, chanterelle: How many grow together. One stands alone, and more stand in a troop that spreads to fit them all.\nbracket: How many shelves are stacked.\nvine: How many stems rise from its foot.\nkapok: How many main limbs leave its trunk.\nbanana: How many leaves are in its crown.\ntreefern: How many fronds are in its crown.\nbamboo: How many canes stand in the clump.\nmonstera, elephantear: How many leaves it has.\nbirdofparadise: How many leaves are in its fan, with a flower for every five.\nheliconia: How many shoots stand in the clump.\nhibiscus: How many flowers it carries.\norchid: How many flowers are on its spray.\nliana: How many stems hang from it.",
            mcp: "a pine's tiers of boughs (4 to 40), a palm's fronds (5 to 40), the limbs an oak's (2 to 7) or beech's (3 to 9) trunk divides into, a boxwood's stems (2 to 12), the plants along a hedge (1 to 40), a hydrangea's flower heads (1 to 24), the stems in a clump of peonies (1 to 9), the flowers in a clump of sunflowers or tulips (1 to 12), a petunia's flowers (3 to 80), a stand of reeds' stems (1 to 120)",
        }
        /// 0 to 100. A pine: how far its boughs droop. A palm: how far its
        /// trunk leans. An oak: how crooked its limbs are.
        bend: whole(0, 100) = Kind::Pine.plant().start.2, of |k| k.plant().start.2 => {
            help: "pine: How far its boughs droop.\npalm, datepalm: How far its trunk leans.\noak, beech, birch, willow, scotspine, cherry: How crooked its limbs are.\nboxwood, hedge, hydrangea, cypress: How uneven its outline is, from freshly clipped to grown out.\npeony: How open its bloom is, from a round bud to full blown.\nsunflower: How far its head nods.\ntulip: How open its cup is.\npetunia: How far it trails from the mound.\nreeds: How far the stems lean and their leaves flop.\nyucca: How far its blades bend over.\nbed: How unevenly its flowers stand.\ndaisy, daffodil: This setting does nothing for this flower.\nflower: How open the bloom is, from a closed bud to full blown.\nsaguaro: How far its arms dip before they rise, as an old saguaro's do.\norganpipe: How far its stems lean out.\nbarrel: How far it leans.\ncandelabra: How far its branches run out before they rise.\npricklypear: How far its pads sprawl.\nagave: How far its leaves curve back.\naloe: How far its leaves spread.\nflyagaric, porcini: Not used. Each mushroom of a troop has its own stage, from a button to an old open cap.\nchanterelle: How wavy its margin is.\nbracket: How wavy the shelves' edges are.\nvine: How far its stems wander.\nkapok: How crooked its limbs are.\nbanana: How torn its leaves are, from whole to shredded.\ntreefern: How far its fronds arch over.\nbamboo: How far its canes lean and bow.\nmonstera: How deeply its leaves are split.\nelephantear: How far its leaves hang.\nbirdofparadise: How far its fan opens.\nheliconia: Under half, its flowers stand upright; from half, they hang.\nhibiscus: How uneven its outline is.\norchid: How far its spray arches over.\nliana: How far down its stems hang.",
            mcp: "how far a pine's boughs droop, a palm's trunk leans, an oak's or beech's limbs are crooked, a boxwood's, hedge's or hydrangea's outline is uneven, how open a peony's bloom is (0 a round bud, 100 full blown) or a tulip's cup, a sunflower's head nods, petunias trail, reeds sway",
        }
        /// A pine: a star and baubles. A palm: coconuts. An oak has none.
        extras: flag = false => {
            help: "pine: A five-pointed star on the top of the tree, metal in the game.\npalm: A cluster of coconuts under the crown.\ndatepalm: Bunches of dates under the crown.\nboxwood, hedge: Berries among the leaves, in the seventh colour.\noak, beech, birch, willow, scotspine: The tree bare, with twigs where its leaves were.\ncherry: The tree bare, with no blossom.\nreeds: The feathery plumes of common reed in place of a bulrush's brown heads.\nyucca: Its tall stalk of cream bells.\nflower: The green under the bloom, the sepals or bracts. Unticked, the bloom is petals alone.\nsaguaro: White flowers and red fruit at the tips.\norganpipe: Flowers at the tips, or on the sides of short stems.\nbarrel: A ring of flowers round its crown.\ncandelabra: Flowers and red capsules on the top segments.\npricklypear: Flowers and fruit on the rims of the top pads.\nagave: A tall branched flower mast.\naloe: A spike of hanging flowers.\nbracket: A stump of its own. Unticked, it stands against the far side of its box.\nvine: Small flowers along its stems and at their tips.\nkapok: The tree bare, with twigs where its leaves were.\nbanana: A bunch of bananas hanging from the crown, with its purple bell: one from each stem of the clump grown tall enough to fruit (see Stems).",
            mcp: "a pine's star, a palm's coconuts, an oak or beech bare of leaves (with twigs), berries on a boxwood or hedge, feathery plumes on reeds in place of a bulrush's brown heads",
        }
        /// How thick a tree's trunk is, as a percentage of what is usual for
        /// its kind and height: [`GIRTH`]'s least to its most, 100 as it
        /// starts out. A plant with no trunk ([`Tree::has_trunk`]) ignores it.
        girth: whole(GIRTH.0, GIRTH.1) = 100 => {
            label: "Trunk width", unit: "%",
            help: "How thick the trunk is, 10 to 200% of the usual for its kind and height. Its limbs follow.",
            mcp: "a tree's trunk width as a percentage of what is usual for its kind (pine, palm, date palm, oak, beech, birch, willow, Scots pine, cypress and cherry, and nothing to a bush or flower), with its limbs thicker or thinner to match",
        }
        /// A pine: how many baubles hang on it, 0 for none to 100.
        baubles: whole(0, 100) = 0 => {
            label: "Baubles", unit: "%",
            help: "How many baubles hang on the tree, from none to one under nearly every bough. They are metal in the game.",
            mcp: "how many baubles hang on a pine",
        }
        /// A pine: whether a garland of tinsel is wound round it.
        tinsel: flag = false => {
            label: "Tinsel",
            help: "A garland of tinsel wound down round the tree, metal in the game.",
            mcp: "a garland of tinsel wound round a pine",
        }
        /// A pine: 0 for no lights, 1 for a string of them, 2 for candles on its boughs.
        lights: whole(0, 2) = 0 => {
            label: "Lights",
            help: "None, a string of lights, or candles on the boughs, 40 at most. Each is a glowing brick.",
            mcp: "a pine's lights: 0 none, 1 a string of lights, 2 candles; 40 at most",
        }
        /// A pine: whether its lights are written with a light on each in the game, or as glowing bricks alone.
        shine: flag = true => {
            label: "Lights shine in the game",
            help: "Each light or candle also lights what is round it in the game, at a small cost to draw.",
            mcp: "whether a pine's lights shine in the game, each with a point light on it, or are glowing bricks alone",
        }
        /// A pine: how far out its tinsel hangs, as a percentage of the way
        /// from the stem to the ends of the boughs at each height:
        /// [`HANG`]'s least to its most.
        hang: whole(HANG.0, HANG.1) = HANG.2 => {
            label: "How far out the tinsel hangs", unit: "%",
            help: "How far from the stem the tinsel is wound, as a share of the boughs' reach. At 100% it lies on their ends.",
            mcp: "how far out a pine's tinsel hangs, a percentage of the way from the stem to the ends of the boughs",
        }
        /// Ivy up the trunk and main limbs of a tree that carries it in
        /// nature, or vines on a kapok, where the tree is big enough
        /// ([`climber_fits`]); unticked, with a note, where it is not
        /// ([`settle`]). Its box is named for each kind, Ivy or Vines.
        ivy: flag = false => {
            help: "oak, beech, birch, scotspine: Ivy climbing the trunk and on up the main limbs, in leafy patches against the bark. Shown on a tree 40 tall or more whose trunk is 4 cells across or more at its foot.\nkapok: Vines (lianas) climbing the trunk, running out along the main limbs with leaves in the light, and hanging from under them. Shown on a kapok 70 tall or more.",
            mcp: "ivy up the trunk and main limbs of an oak, beech, birch or Scots pine 40 tall or more with a trunk 4 cells across or more, or vines (lianas) climbing a kapok 70 tall or more and hanging from its limbs; on any other kind, or a tree too small, it is unticked and `get_workspace` says why under `ivy_set_because`",
        }
        /// How far a tree's ivy has grown, or how long a kapok's vines are:
        /// [`GROWTH`]'s least to its most, starting at the look the box had
        /// before this setting (see `climber`). Its slider is named for each
        /// kind and shown only with the box ticked.
        growth: whole(GROWTH.0, GROWTH.1) = GROWTH.2 => {
            help: "oak, beech, birch, scotspine: How far the ivy has grown: at 0 a few short strands at the foot of the trunk, at 50 up the trunk and on along some of the main limbs, and at 100 the whole trunk and every main limb, thicker with leaves.\nkapok: How long the vines are: how far they run out along the main limbs, from a short way to nearly their ends, and how far their stems hang from them, from a short way down to near the ground.",
            mcp: "with `ivy` ticked, how far the ivy has grown (0 a few strands at the foot of the trunk, 100 the whole trunk and every main limb, thicker) or how long a kapok's vines are (how far they run along its limbs and hang from them, at 100 to near the ground)",
        }
        /// A banana: how many stems (pseudostems) stand in its clump, the
        /// mother plant and the suckers round it (see `jungle::banana`).
        /// Other kinds ignore it.
        stems: whole(1, 4) = 1 => {
            label: "Stems",
            help: "How many stems stand in the clump, from one rootstock: the tallest, the mother plant, and up to three suckers round it, each shorter than the last and clear of the others. Each stem grown to 0.7 of the tallest's height or more carries its own bunch when A bunch of bananas is ticked.",
            mcp: "a banana's stems in its clump, 1 to 4: the mother plant and up to three shorter suckers round it; with `extras`, each stem 0.7 of the tallest's height or more carries its own bunch",
        }
    }

    also {
        /// A single flower head: which flower, which way it faces and what lies with it.
        bloom: Bloom = Bloom::default(), clamp |t| t.bloom.clamped();
        /// A plant in a pot: the pot, the plant in it, and a trellis's lattice and climber.
        pot: Pot = Pot::default(), clamp |t| t.pot.clamped();
        /// A yucca or an aloe: how far it has grown up on a trunk, 0 for none
        /// (a rosette on the ground) to 100: a yucca becomes a Joshua tree and
        /// an aloe a quiver tree (the user, 2026-11-18). Other kinds ignore it.
        trunk: i32 = 0, clamp |t| t.trunk.clamp(0, 100);
        /// The climbing vine: what it climbs.
        climb: Climb = Climb::Wall;
    }
}
