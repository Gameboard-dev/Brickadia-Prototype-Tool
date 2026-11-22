//! Plants: trees, bushes and flowers, each kind grown by the method that
//! suits it. The kinds are listed in [`Kind`]; grass is laid out apart, in
//! [`crate::grass`].
//!
//! A plant is one solid, described as a distance function like every other
//! form (see `sdf`), and fitted by the cell-by-cell fitter (`fit_volume`).
//! The solid is the union of a few thousand simple parts: tapered round
//! branches, the eight-sided segments of a palm's trunk, and the rough
//! rounded masses of an oak's leaves. Each part carries a colour number, and
//! a brick takes the number of the part it lies deepest in.
//!
//! What the trees have in common is the skeleton: a trunk that puts out
//! limbs, each described by a few numbers, after Weber and Penn, "Creation
//! and rendering of realistic trees" (1995):
//! https://courses.cs.duke.edu/fall02/cps124/resources/p119-weber.pdf
//! Their model is one recursive rule with some forty numbers per level. It
//! is not used whole here, because the species differ in kind and not
//! only in numbers, and a rule general enough for all of them describes
//! none of them closely. The first three show the difference:
//!
//! - A **pine** (a spruce or fir) has one straight stem that puts out a
//!   whorl of boughs each year. It is built tier by tier (see [`pine`]).
//! - A **palm** has one unbranched stem and a single crown of fronds, set
//!   round it by the golden angle (see [`palm`]).
//! - An **oak** has no leading stem above its short trunk: it divides again
//!   and again, and is grown by a recursive rule (see [`broadleaf`], which
//!   grows the beech, birch, willow, Scots pine and cherry too, each by a
//!   `Habit` of its own).
//!
//! Space colonisation (Runions, Lane and Prusinkiewicz 2007) was the other
//! candidate for the oak:
//! https://algorithmicbotany.org/papers/colonization.egwnp2007.pdf
//! It grows branches towards points scattered through the crown, and gives
//! fine irregular broadleaf crowns. It was not taken, for two reasons. Its
//! branches are as thin as its node spacing at any size, where a tree in
//! bricks wants a few heavy limbs a cell or more thick, which a rule that
//! divides a limb's cross-section gives by construction. And every point
//! influences every branch near it, so a small change to a setting grows a
//! different tree, where here a seed is one tree whose height, spread and
//! foliage can be changed while it stays itself.
//!
//! Evaluating the union is the cost. Every part is filed in a grid of
//! buckets (see [`Model::new`]), as `sdf::PolyDist` files a path's segments,
//! so a sample is compared with the handful of parts near it and not with
//! all of them.

use crate::fit_volume;
use crate::pattern::Numbers;
use crate::shapes::{CellBrick, CUBE};
use glam::DVec3;
use std::f64::consts::{FRAC_1_SQRT_2, PI, TAU};

mod bloom;
pub use bloom::{Bloom, Flower, FLOWERS, MOST_TILT};
mod over;
pub use over::{Over, PROUD};
mod potted;
pub use potted::{least_box, too_small, usual_box, Pot, BARE, MOST_POT_HEIGHT, MOST_SLATS};
mod succulent;
mod fungus;
mod small;
mod vine;
pub use vine::{Climb, CLIMBS};
mod jungle;
pub use jungle::{LIANA_WALL, ORCHID_LEAST};
mod climber;
pub use climber::{climber_fits, settle, Climber, Unfit, GROWTH, LEAST_CLIMBED_TRUNK};
#[cfg(test)]
mod tests_climber;
#[cfg(test)]
mod tests_jungle;
mod settings;
pub use settings::{Tree, TreeTable, ANY_COUNT};
mod model;
pub use model::*;
mod pine;
use pine::*;
mod palm;
use palm::*;
mod broadleaf;
use broadleaf::*;
mod garden;
pub use garden::*;
mod lay;
pub use lay::*;
mod size;
pub use size::{resized, size_of, Held};
#[cfg(test)]
mod tests_new_kinds;
#[cfg(test)]
mod tests_sized;
#[cfg(test)]
mod tests_cells;

/// The golden angle, in radians: the turn between one leaf and the next
/// that never lines two leaves up, so each has the most light (Vogel 1979).
/// A coconut palm's fronds are set about 137.5 degrees apart.
/// https://en.wikipedia.org/wiki/Golden_angle
pub const GOLDEN_ANGLE: f64 = 2.399_963_229_728_653;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Pine,
    Palm,
    Oak,
    /// a tall smooth-barked tree with a dense domed crown
    Beech,
    /// a dense rounded shrub
    Boxwood,
    /// the same shrub clipped to a wall of any length
    Hedge,
    /// a clump of stems each with one many-petalled bloom
    Peony,
    Sunflower,
    Tulip,
    /// a rounded shrub with large domed heads of small flowers
    Hydrangea,
    /// a low mound of trumpet flowers that trails
    Petunia,
    /// a stand of bulrushes or of plumed reeds
    Reeds,
    /// a slender white-barked tree with fine hanging twigs
    Birch,
    /// a weeping willow
    Willow,
    /// a date palm: a stout rough trunk and a ball of stiff fronds
    DatePalm,
    /// a Scots pine: a bare trunk and a flat crown of plates
    ScotsPine,
    /// an upright cypress or juniper
    Cypress,
    /// a rosette of sword leaves
    Yucca,
    Daisy,
    Daffodil,
    /// a bed of mixed flowers
    Bed,
    /// a Japanese flowering cherry in blossom
    Cherry,
    /// a single flower head with no plant under it (see [`bloom`])
    Flower,
    /// a plant in a pot, or the pot alone (see [`Pot`])
    Potted,
    /// a hanging basket
    Basket,
    /// a window box
    WindowBox,
    /// a trellis in a planter, with a climber
    Trellis,
    // The cacti and succulents (docs/plan/plants.md Part 2): the nine the
    // user chose of the thirteen (2026-11-18), the yucca among them above,
    // less the echeveria, taken out on 2026-11-19.
    /// a saguaro: one ribbed column with upturned arms
    Saguaro,
    /// an organ pipe cactus: many ribbed stems from the ground
    OrganPipe,
    /// a barrel cactus: one ribbed ball or squat column
    Barrel,
    /// a candelabra euphorbia: a bare trunk under a crown of jointed ridged branches
    Candelabra,
    /// a prickly pear: flat pads on pads
    PricklyPear,
    /// an agave: a rosette of broad toothed grey leaves
    Agave,
    /// an aloe: a rosette of narrower fleshy leaves
    Aloe,
    // The fungi (Part 3): the four the user kept on seeing them in the
    // editor (2026-11-19). The field mushroom, morel, parasol, puffball and
    // shaggy ink cap were taken out then.
    /// the fly agaric: a red cap with white warts
    FlyAgaric,
    /// a porcini: a brown bun on a fat stem
    Porcini,
    /// a chanterelle: a yellow funnel
    Chanterelle,
    /// bracket fungi: shelves on wood
    Bracket,
    /// a climbing vine, up a wall or round a post (with the trellis in Potted)
    Vine,
    // The jungle (the user, 2026-11-20): the canopy, understorey and
    // ground of Tropical's landscapes, and what grows on their trunks
    // (see [`jungle`]).
    /// a kapok: a tall trunk flared into plank buttresses, under a wide flat crown
    Kapok,
    /// a banana: a soft trunk of leaf sheaths under paddle leaves, often torn
    Banana,
    /// a tree fern: a thin trunk and a crown of arching fronds
    TreeFern,
    /// a clump of bamboo: tall jointed canes with sprays of leaves
    Bamboo,
    /// a monstera: large leaves split towards the midrib
    Monstera,
    /// an elephant ear: huge heart-shaped leaves on long stalks
    ElephantEar,
    /// a bird of paradise: a fan of paddle leaves and beaked orange and blue flowers
    BirdOfParadise,
    /// a heliconia: paddle leaves and lobster-claw bracts, upright or hanging
    Heliconia,
    /// a hibiscus: a shrub with large red or pink flowers
    Hibiscus,
    /// an orchid clinging to a trunk
    Orchid,
    /// a liana: a woody climber up a trunk whose stems hang from the crown
    Liana,
}

/// Which group of plants a kind is in, the first of the Plant form's two
/// drop-downs (docs/plan/plants.md Part 1). Every kind has one, kept in
/// its row of [`PLANTS`], and a category is never saved: it follows from
/// the kind. `Fungi` had no kinds, and no place in the menu, until
/// phase 8 brought them.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Category {
    Tree,
    Flower,
    Bush,
    Potted,
    Fungi,
    /// cacti and succulents
    Succulent,
    /// the climbing vine and the liana, which grow up a wall, a post or a trunk
    Climbers,
}

impl Category {
    /// Every category, in the user's order (Tree, Flower, Bush, Potted,
    /// Fungi, Cacti & succulents, Climbers). A menu sorts them by title.
    pub const ALL: [Category; 7] = [Category::Tree, Category::Flower, Category::Bush, Category::Potted, Category::Fungi, Category::Succulent, Category::Climbers];

    /// Its kinds, in the order of [`PLANTS`].
    pub fn kinds(self) -> impl Iterator<Item = Kind> {
        PLANTS.into_iter().filter(move |p| p.category == self).map(|p| p.kind)
    }

    /// Its name in a menu.
    pub fn title(self) -> &'static str {
        match self {
            Category::Tree => "Tree",
            Category::Flower => "Flower",
            Category::Bush => "Bush",
            Category::Potted => "Potted",
            Category::Fungi => "Fungi",
            Category::Succulent => "Cacti & succulents",
            Category::Climbers => "Climbers",
        }
    }
}

/// How a kind is grown.
#[derive(Clone, Copy)]
enum Grow {
    /// one function of the plant, its height and its spread
    Plain(fn(&mut Grown, &Tree, f64, f64)),
    /// [`broadleaf`] with a habit of its own; `fallen` for a kind whose
    /// line, closed, means fallen blossom under it (the cherry)
    Broadleaf { habit: &'static Habit, fallen: bool },
    /// grown straight and laid along its line, or each of several lines:
    /// a hedge, or a stand of reeds (see `Model::grown`)
    Along,
    /// not grown here: a pot laid out by `crate::furniture`'s code, with
    /// the plant in it grown there (see [`Pot`])
    Pot,
}

/// One kind of plant: everything about it but the code that grows it.
///
/// Each of these was a `match` over every kind of its own (eight of
/// them), kept in step by hand; at the forty-odd kinds that phases 5 and 6
/// bring, that was some 360 arms. A new kind is now one row and its
/// growing function. Plain data and plain `fn` pointers rather than a
/// trait object per kind: a plant is grown once a build and its row read
/// a few times a build, so neither costs anything, and a row reads as one
/// line.
#[derive(Clone, Copy)]
pub struct Plant {
    pub kind: Kind,
    /// its word in a save
    pub word: &'static str,
    pub category: Category,
    /// fullness, count and bend as it starts out
    pub start: (i32, i32, i32),
    /// the fewest and most of whatever `count` counts
    pub count: (i32, i32),
    /// the height and spread it starts at, in cells
    pub size: (f64, f64),
    /// the least it may be tall, in cells
    pub least_height: f64,
    /// Added to the numbers its seed gives, so that each kind has numbers
    /// of its own from one seed. Fixed per kind and never its place in this
    /// table, so that a kind added or taken out changes no other kind's
    /// plants: no kind has 4, which a kind that is gone had.
    pub salt: u64,
    /// whether it has a trunk whose thickness `Tree::girth` sets
    pub trunk: bool,
    /// whether it lies along a line the form's points give (see [`Lay`])
    pub along: bool,
    /// what climbs it in nature, which its Ivy (or Vines) box grows on it
    /// where it is big enough (see [`climber_fits`]): `None` for a kind
    /// nothing climbs, or nothing that would show. The kinds and why are
    /// in `climber`'s notes.
    pub climber: Option<Climber>,
    grow: Grow,
}

/// The least a flower that may be built small may be tall: the user's
/// smallest flowers stand 6 cells tall (see `small`).
const SMALL_LEAST: f64 = 6.0;

/// Every kind, in the order of [`Kind`]: `PLANTS[kind as usize]` is the
/// kind's own row, which a test holds to (`every_kind_has_its_own_row`).
/// The comments on sizes say why a kind starts at the size it does.
pub const PLANTS: [Plant; 50] = {
    use Category::*;
    use Grow::*;
    #[allow(clippy::too_many_arguments)]
    const fn row(kind: Kind, word: &'static str, category: Category, start: (i32, i32, i32), count: (i32, i32), size: (f64, f64), salt: u64, trunk: bool, grow: Grow) -> Plant {
        Plant { kind, word, category, start, count, size, least_height: LEAST_HEIGHT, salt, trunk, along: false, climber: None, grow }
    }
    [
        row(Kind::Pine, "pine", Tree, (60, 15, 50), (4, 40), (140.0, 36.0), 0, true, Plain(pine)),
        row(Kind::Palm, "palm", Tree, (60, 20, 45), (5, 40), (120.0, 44.0), 1, true, Plain(coconut_palm)),
        Plant { climber: Some(Climber::Ivy), ..row(Kind::Oak, "oak", Tree, (60, 5, 50), (2, 7), (110.0, 62.0), 2, true, Broadleaf { habit: &OAK, fallen: false }) },
        // (a beech is about three quarters as wide as it is tall)
        Plant { climber: Some(Climber::Ivy), ..row(Kind::Beech, "beech", Tree, (65, 6, 30), (3, 9), (140.0, 52.0), 7, true, Broadleaf { habit: &BEECH, fallen: false }) },
        row(Kind::Boxwood, "boxwood", Bush, (60, 6, 40), (2, 12), (40.0, 21.0), 3, false, Plain(boxwood)),
        // a hedge's spread is half its thickness; its length is apart (see [`Model::with_length`])
        Plant { along: true, ..row(Kind::Hedge, "hedge", Bush, (60, 5, 25), (1, 40), (36.0, 12.0), 8, false, Along) },
        // a peony's spread is half the width of a full-blown bloom
        Plant { least_height: SMALL_LEAST, ..row(Kind::Peony, "peony", Flower, (60, 3, 75), (1, 9), (56.0, 10.0), 9, false, Plain(peony)) },
        // a flower's spread is its head's: half the width of a
        // sunflower's head, petals and all, and of a tulip's cup
        Plant { least_height: SMALL_LEAST, ..row(Kind::Sunflower, "sunflower", Flower, (60, 3, 40), (1, 12), (90.0, 17.0), 5, false, Plain(sunflower)) },
        Plant { least_height: SMALL_LEAST, ..row(Kind::Tulip, "tulip", Flower, (60, 5, 30), (1, 12), (64.0, 6.0), 6, false, Plain(tulip)) },
        row(Kind::Hydrangea, "hydrangea", Bush, (60, 9, 30), (1, 24), (46.0, 28.0), 10, false, Plain(hydrangea)),
        // (a petunia is a hand high and several across)
        Plant { least_height: SMALL_LEAST, ..row(Kind::Petunia, "petunia", Flower, (60, 26, 40), (3, 80), (20.0, 26.0), 11, false, Plain(petunia)) },
        // a stand of reeds' spread is half its width; its length is apart, as a hedge's is
        Plant { along: true, ..row(Kind::Reeds, "reeds", Bush, (60, 24, 35), (1, 120), (84.0, 10.0), 12, false, Along) },
        // (no kind has 13, which grass had: it is the Landscape form, `crate::grass`)
        Plant { climber: Some(Climber::Ivy), ..row(Kind::Birch, "birch", Tree, (60, 8, 35), (3, 9), (130.0, 34.0), 14, true, Broadleaf { habit: &BIRCH, fallen: false }) },
        row(Kind::Willow, "willow", Tree, (60, 5, 45), (3, 9), (100.0, 58.0), 15, true, Broadleaf { habit: &WILLOW, fallen: false }),
        row(Kind::DatePalm, "datepalm", Tree, (60, 34, 10), (8, 60), (120.0, 40.0), 16, true, Plain(date_palm)),
        Plant { climber: Some(Climber::Ivy), ..row(Kind::ScotsPine, "scotspine", Tree, (60, 5, 55), (3, 9), (130.0, 44.0), 17, true, Broadleaf { habit: &SCOTS, fallen: false }) },
        // (one column: its count has nothing to count)
        row(Kind::Cypress, "cypress", Tree, (60, 1, 15), (1, 1), (110.0, 11.0), 18, true, Plain(cypress)),
        // (with Trunk above 0, a Joshua tree: see `succulent::yucca_plant`)
        row(Kind::Yucca, "yucca", Succulent, (55, 34, 25), (8, 80), (34.0, 24.0), 19, false, Plain(succulent::yucca_plant)),
        // a daisy's and a daffodil's spread is half the width of its flower
        Plant { least_height: SMALL_LEAST, ..row(Kind::Daisy, "daisy", Flower, (50, 7, 30), (1, 20), (40.0, 6.0), 20, false, Plain(daisies)) },
        Plant { least_height: SMALL_LEAST, ..row(Kind::Daffodil, "daffodil", Flower, (50, 5, 30), (1, 20), (46.0, 6.0), 21, false, Plain(daffodils)) },
        // a bed's spread is how far the bed reaches
        Plant { least_height: SMALL_LEAST, ..row(Kind::Bed, "bed", Flower, (50, 14, 40), (2, 40), (56.0, 36.0), 22, false, Plain(bed)) },
        // (wider than it is tall)
        row(Kind::Cherry, "cherry", Tree, (60, 7, 40), (3, 9), (84.0, 56.0), 23, true, Broadleaf { habit: &CHERRY, fallen: true }),
        // A single flower's spread is half the width of the bloom full
        // blown, and its height the bloom's own depth. Its count is unused;
        // its bend is how open it is.
        row(Kind::Flower, "flower", Flower, (60, 1, 60), (1, 1), (28.0, 24.0), 24, false, Plain(bloom::flower)),
        // The plants in pots, as they started as furniture: the height of
        // its box, and half its depth (see `potted::usual_box`). Their
        // fullness, count and bend are not read.
        Plant { least_height: 6.0, ..row(Kind::Potted, "potted", Potted, (60, 1, 0), (1, 1), (46.0, 13.0), 25, false, Pot) },
        Plant { least_height: 6.0, ..row(Kind::Basket, "basket", Potted, (60, 1, 0), (1, 1), (44.0, 14.0), 26, false, Pot) },
        Plant { least_height: 6.0, ..row(Kind::WindowBox, "windowbox", Potted, (60, 1, 0), (1, 1), (26.0, 7.0), 27, false, Pot) },
        Plant { least_height: 6.0, ..row(Kind::Trellis, "trellis", Potted, (60, 1, 0), (1, 1), (56.0, 5.0), 28, false, Pot) },
        // The cacti and succulents, at the sizes plants.md 2.2 gives them:
        // the saguaro's spread is its arms' reach, a rosette's half its
        // width. A barrel's count is its ribs, held to what its girth has
        // room for (see `succulent::ribs`), and the smallest of them may
        // be 6 tall, where a barrel is a ball (plants.md 1.5).
        row(Kind::Saguaro, "saguaro", Succulent, (50, 3, 10), (0, 8), (120.0, 30.0), 29, false, Plain(succulent::saguaro)),
        row(Kind::OrganPipe, "organpipe", Succulent, (50, 9, 30), (3, 30), (90.0, 30.0), 30, false, Plain(succulent::organ_pipe)),
        Plant { least_height: 6.0, ..row(Kind::Barrel, "barrel", Succulent, (50, 21, 0), (8, 40), (30.0, 16.0), 31, false, Plain(succulent::barrel)) },
        row(Kind::Candelabra, "candelabra", Succulent, (60, 14, 40), (4, 40), (110.0, 40.0), 32, false, Plain(succulent::candelabra)),
        row(Kind::PricklyPear, "pricklypear", Succulent, (50, 12, 40), (3, 60), (40.0, 30.0), 33, false, Plain(succulent::prickly_pear)),
        // (an agave is half again as wide as it is tall; an aloe about as wide)
        row(Kind::Agave, "agave", Succulent, (50, 30, 40), (8, 60), (40.0, 32.0), 34, false, Plain(succulent::agave)),
        row(Kind::Aloe, "aloe", Succulent, (40, 20, 30), (8, 40), (30.0, 18.0), 35, false, Plain(succulent::aloe)),
        // (no kind has 36, which the echeveria had)
        // The fungi, about their real size beside a player 25 tall, a
        // microbrick being about 7 cm (see `fungus`): 6 to 8 tall, ankle to
        // shin, with caps 3 to 7 across. plants.md 3.2 had them 12 to 40
        // tall, some taller than a player, which the user found far too
        // large (2026-11-18). A single mushroom's spread is its cap's half
        // width, a group's how far it reaches; a bracket's how far a shelf
        // reaches, its height the stack of shelves on its host. Each may be
        // 6 tall, a cap on a stem (plants.md 1.5). Count is how many, and a
        // bracket's its tiers.
        Plant { least_height: 6.0, ..row(Kind::FlyAgaric, "flyagaric", Fungi, (50, 1, 60), (1, 30), (7.0, 3.0), 37, false, Plain(fungus::fly_agaric)) },
        Plant { least_height: 6.0, ..row(Kind::Porcini, "porcini", Fungi, (50, 1, 60), (1, 30), (6.0, 3.0), 38, false, Plain(fungus::porcini)) },
        Plant { least_height: 6.0, ..row(Kind::Chanterelle, "chanterelle", Fungi, (50, 1, 40), (1, 30), (6.0, 2.5), 41, false, Plain(fungus::chanterelle)) },
        Plant { least_height: 6.0, ..row(Kind::Bracket, "bracket", Fungi, (40, 4, 30), (1, 12), (10.0, 4.0), 45, false, Plain(fungus::bracket)) },
        // the climbing vine: about the height and reach of the user's Creeping Vine (see `vine`)
        row(Kind::Vine, "vine", Climbers, (60, 5, 40), (1, 12), (80.0, 30.0), 46, false, Plain(vine::vine)),
        // The jungle, at their real sizes beside a player 25 tall (a
        // microbrick is about 7 cm), but the kapok, which is 60 m and more
        // in a rainforest, 800 microbricks: it is kept a tree's size here,
        // the tallest of them. A banana 4 m, a tree fern 4.5 m, a clump of
        // bamboo 8 m; a monstera and an elephant ear under 2 m, a bird of
        // paradise 1.7 m, a heliconia 2.4 m and a hibiscus 2.4 m. An
        // orchid's spread is how far it stands out from the trunk it
        // clings to, and a liana's how far its stems hang out from it (see
        // `jungle`). Counts: the kapok's main limbs, the leaves or fronds
        // of the rest, a clump's canes or shoots, a hibiscus's and an
        // orchid's flowers, and the stems that hang from a liana.
        Plant { climber: Some(Climber::Vines), ..row(Kind::Kapok, "kapok", Tree, (60, 6, 30), (3, 9), (180.0, 72.0), 47, true, Plain(jungle::kapok)) },
        row(Kind::Banana, "banana", Tree, (60, 9, 40), (4, 16), (56.0, 24.0), 48, true, Plain(jungle::banana)),
        row(Kind::TreeFern, "treefern", Tree, (60, 14, 40), (6, 28), (64.0, 28.0), 49, true, Plain(jungle::tree_fern)),
        row(Kind::Bamboo, "bamboo", Tree, (60, 14, 30), (3, 40), (110.0, 24.0), 50, false, Plain(jungle::bamboo)),
        row(Kind::Monstera, "monstera", Bush, (60, 8, 60), (3, 16), (26.0, 14.0), 51, false, Plain(jungle::monstera)),
        row(Kind::ElephantEar, "elephantear", Bush, (60, 6, 40), (2, 12), (30.0, 14.0), 52, false, Plain(jungle::elephant_ear)),
        row(Kind::BirdOfParadise, "birdofparadise", Flower, (60, 10, 40), (4, 20), (24.0, 10.0), 53, false, Plain(jungle::bird_of_paradise)),
        row(Kind::Heliconia, "heliconia", Flower, (60, 5, 30), (1, 10), (34.0, 12.0), 54, false, Plain(jungle::heliconia)),
        row(Kind::Hibiscus, "hibiscus", Bush, (60, 12, 30), (1, 40), (34.0, 15.0), 55, false, Plain(jungle::hibiscus)),
        Plant { least_height: ORCHID_LEAST, ..row(Kind::Orchid, "orchid", Flower, (60, 6, 40), (1, 12), (10.0, 5.0), 56, false, Plain(jungle::orchid)) },
        row(Kind::Liana, "liana", Climbers, (60, 7, 60), (1, 16), (90.0, 24.0), 57, false, Plain(jungle::liana)),
    ]
};

/// The kinds on offer, with the names they are written and read by: the
/// first two columns of [`PLANTS`], as the editor reads them.
pub const KINDS: [(Kind, &str); 50] = {
    let mut kinds = [(Kind::Pine, ""); 50];
    let mut i = 0;
    while i < PLANTS.len() {
        kinds[i] = (PLANTS[i].kind, PLANTS[i].word);
        i += 1;
    }
    kinds
};

impl Kind {
    /// This kind's row of [`PLANTS`].
    pub fn plant(self) -> &'static Plant {
        &PLANTS[self as usize]
    }
}

// The growing functions that take more than a plant's own four numbers,
// as the table's `Plain` wants them.
fn coconut_palm(g: &mut Grown, tree: &Tree, height: f64, spread: f64) {
    palm(g, tree, height, spread, false)
}
fn date_palm(g: &mut Grown, tree: &Tree, height: f64, spread: f64) {
    palm(g, tree, height, spread, true)
}
fn daisies(g: &mut Grown, tree: &Tree, height: f64, spread: f64) {
    clump(g, tree, height, spread, daisy_at)
}
fn daffodils(g: &mut Grown, tree: &Tree, height: f64, spread: f64) {
    clump(g, tree, height, spread, daffodil_at)
}

/// The most lights a pine carries, strung or as candles. Each is a light
/// the game must draw, and dozens of them close together are what slows
/// it, so they are few.
pub const MOST_LIGHTS: usize = 40;

/// The least and most of [`Tree::girth`]: a tenth of the usual trunk to
/// twice it. The least was half, which the user lowered to a tenth
/// (2026-11-18) for thinner trunks than a kind's usual. Each kind still
/// has a least trunk in cells (see `broadleaf`, `pine`, `palm` and
/// `cypress`), which a small tree reaches above a tenth.
pub const GIRTH: (i32, i32) = (10, 200);

impl Tree {
    /// The fewest and most of whatever `count` counts, for a kind.
    pub fn count_range(kind: Kind) -> (i32, i32) {
        kind.plant().count
    }

    /// Whether a kind has a trunk whose thickness [`Tree::girth`] sets: the
    /// trees. A bush's stems and a flower's stalk are a cell or two thick
    /// already, which is the least a brick can show, and half of that
    /// would be nothing and twice it a post.
    pub fn has_trunk(kind: Kind) -> bool {
        kind.plant().trunk
    }

    /// What a trunk's usual thickness is multiplied by.
    fn stout(&self) -> f64 {
        self.girth.clamp(GIRTH.0, GIRTH.1) as f64 / 100.0
    }

    /// The least a plant of a kind may be tall, in cells: under a dozen
    /// cells nothing has room for a stem with anything on it.
    pub fn least_height(kind: Kind) -> f64 {
        kind.plant().least_height
    }

    /// The least a plant of a kind may reach to each side, in cells:
    /// [`LEAST_SPREAD`], or a cell for a fungus, whose cap at its real size
    /// is two or three microbricks across.
    pub fn least_spread(kind: Kind) -> f64 {
        if kind.plant().category == Category::Fungi { FUNGUS_LEAST_SPREAD } else { LEAST_SPREAD }
    }

    /// Whether a kind lies along a line the form's points give (see [`Lay`]).
    pub fn lies_along(kind: Kind) -> bool {
        kind.plant().along
    }

    /// The height and spread a tree of a kind starts at, in cells. Large,
    /// because a tree's detail is a cell or two across at any size: a
    /// small tree has room for its outline and nothing more.
    pub fn usual_size(kind: Kind) -> (f64, f64) {
        kind.plant().size
    }
}

/// A tree's trunk, read from the skeleton it is grown with: what an orchid
/// clings to and a liana climbs in a landscape (`crate::grass::land`).
#[derive(Clone, Debug)]
pub struct Trunk {
    path: Vec<DVec3>,
    radius: Vec<f64>,
    /// Laid as a palm's is, ring by ring (see [`palm`]), and not as
    /// [`Grown::trunk`] lays a broadleaf's: how much its rings widen to
    /// their tops, 0 for a broadleaf's.
    palm: Option<f64>,
}

/// The trunk of the tree `tree`, `height` tall and reaching `spread`, as
/// it is grown ([`Model::grow`]): `None` for a plant with none. Grown and
/// not filed, which is the cost of a build that is not had: a few
/// milliseconds for a large tree.
pub fn trunk(tree: &Tree, height: f64, spread: f64) -> Option<Trunk> {
    if !Tree::has_trunk(tree.kind) {
        return None;
    }
    let (tree, _, _, grown) = Model::grow(tree, height, spread, &[], None, true);
    let first = grown.limbs.into_iter().next().filter(|limb| limb.parent.is_none() && limb.path.len() >= 2)?;
    Some(Trunk { path: first.path, radius: first.radius, palm: match tree.kind { Kind::Palm => Some(0.65), Kind::DatePalm => Some(1.3), _ => None } })
}

impl Trunk {
    /// How high it goes, from its foot.
    pub fn top(&self) -> f64 {
        self.path.last().map_or(0.0, |p| p.z)
    }

    /// Where the trunk is `z` cells over its foot: its middle, from the
    /// point the tree stands on, and how far from that middle its low y
    /// side is `aside` cells along x from it. `None` above its top, or
    /// past its side.
    ///
    /// A trunk is eight-sided with a face on each side square to the grid
    /// (see [`Shape::Column`]): its low y side is that face, as far from
    /// the middle as the trunk's size there, until the slanting faces
    /// take over. A broadleaf's sizes are on the lattice and its slants a
    /// whole number of cells out ([`Grown::trunk`]); a palm's rings are
    /// three tenths in from what the skeleton says at their foot and
    /// widen to their tops, and are regular: its face is given half way
    /// out, within half a ring's widening of the trunk at every height.
    pub fn face(&self, z: f64, aside: f64) -> Option<(glam::DVec2, f64)> {
        let i = (1..self.path.len()).find(|&i| self.path[i].z >= z)?;
        let (a, b) = (self.path[i - 1], self.path[i]);
        let t = ((z - a.z) / (b.z - a.z).max(1e-9)).clamp(0.0, 1.0);
        let r = self.radius[i - 1] + (self.radius[i] - self.radius[i - 1]) * t;
        let (size, slant) = if let Some(widen) = self.palm { (r - 0.3 + widen / 2.0, (r - 0.3 + widen / 2.0) * std::f64::consts::SQRT_2) } else { let size = (r - 0.5).round() + 0.5; (size, (size * std::f64::consts::SQRT_2).round()) };
        let deep = size.min(slant - aside.abs());
        (deep > 0.5).then(|| (a.lerp(b, t).truncate(), deep))
    }
}

/// How many times its own thickness a hedge is long when it is given no length.
pub const HEDGE_LENGTH: f64 = 3.0;

/// The least a tree may be, in cells: below this there is no room for a
/// trunk with anything on it.
pub const LEAST_HEIGHT: f64 = 12.0;
pub const LEAST_SPREAD: f64 = 3.0;
/// The least a fungus may reach to each side (see [`Tree::least_spread`]).
pub const FUNGUS_LEAST_SPREAD: f64 = 1.0;

// The colour numbers. 0 is the trunk, since the first colour of a set is
// the one a pattern's ground has to itself (see `pattern::colour_of`).
pub const TRUNK: u8 = 0;
/// leaves or needles, of the middle tone
pub const LEAF: u8 = 1;
/// leaves in shade: the inside of a bough, the underside of a mass, old fronds
pub const LEAF_DARK: u8 = 2;
/// new growth: the tips of sprays, the tops of masses, young fronds
pub const LEAF_LIGHT: u8 = 3;
/// limbs and boughs, and the rings round a palm's trunk
pub const LIMB: u8 = 4;
/// The top of a pine's boughs, which a snowy set of colours paints white;
/// the midrib of a palm's frond.
pub const TOP: u8 = 5;
/// baubles of one colour; coconuts
pub const EXTRA: u8 = 6;
/// the star, and baubles of another colour; the fibre under a palm's crown
pub const STAR: u8 = 7;
// A pine's decorations are parts of their own, so that the game's file
// can make the right ones metal and give the right ones a light, whatever
// colours they have been given. A plant has eight colours and no more
// (see `pattern::colour_of`, which goes round them), so these take the
// colour of a number already there: the two golds and the flame that of
// the star, the pale bauble that of the snow on a bough, and a candle
// that of the red bauble.
/// a pine's baubles in the star's colour
pub const BAUBLE_GOLD: u8 = 14;
/// a pine's baubles in the colour of its boughs' tops (snow, on a snowy one)
pub const BAUBLE_PALE: u8 = 12;
/// a pine's tinsel
pub const TINSEL: u8 = 21;

/// How far out a pine's tinsel may hang, as a percentage of the way from
/// its stem to its outline: the least, the most, and where it starts. At
/// the least it is wound close round the stem inside the boughs, and at
/// the most a little beyond their ends, hanging free between the tiers.
pub const HANG: (i32, i32, i32) = (40, 110, 80);
/// a pine's lights and its candles' flames
pub const FLAME: u8 = 28;
/// a pine's candles
pub const WAX: u8 = 13;
// Ivy and vines (see `climber`): numbers past the eight of a tree's own,
// so that a set of colours with twelve gives them colours of their own
// (the sets of the kinds that carry them, in the editor's `paint`), and
// one of eight, a player's own, paints them by going round
// (`pattern::colour_of`): the stem as a leaf, the leaves as the tree's
// own three greens. Not the eight a tree has already: an oak's are all
// in use, and ivy, evergreen, is green on an oak in its autumn gold.
/// the woody stems of ivy and of vines
pub const IVY_STEM: u8 = 8;
/// ivy's or a vine's leaves, of the middle tone
pub const IVY: u8 = 9;
/// ivy's leaves in shade, under a patch or on its underside
pub const IVY_DARK: u8 = 10;
/// ivy's leaves in the light, on the top of a patch
pub const IVY_LIGHT: u8 = 11;

// Grass and its pond: the bed under the water, which reeds' heads share; the water; sand; and stones.
pub const BED: u8 = LIMB;
pub const WATER: u8 = TOP;
pub const SAND: u8 = EXTRA;
pub const STONE: u8 = STAR;

/// Where the middle of a palm's trunk is at each height, for tests.
#[cfg(test)]
fn level_middle(model: &Model, z: f64) -> Option<glam::DVec2> {
    let trunk = &model.limbs[0];
    trunk.path.windows(2).find(|w| w[0].z <= z && z <= w[1].z).map(|w| w[0].lerp(w[1], (z - w[0].z) / (w[1].z - w[0].z).max(1e-9)).truncate())
}

#[cfg(test)]
mod tests;
