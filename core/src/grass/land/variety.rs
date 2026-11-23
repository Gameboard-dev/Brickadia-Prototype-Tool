//! How a landscape's plants differ from one another (the user,
//! 2026-11-22: "All the trees/plants look very similar when I use
//! 'Randomize' on Landscape. Perhaps they could be sized differently, or
//! more of their sliders randomized within realistic limits"): a tree's
//! age, each kind's limits, the share of each kind with its extras or
//! ivy, and what a tree is made by its age and where it stands. Drawn by
//! [`super::planting`]; moved out of `land.rs` by concern.

use super::{between, jungle_heights, Climate, Numbers, Planted, Ranges};
use crate::tree::Kind;

/// How old a landscape's tree is: what its height, its width against its
/// height, its trunk, its crookedness and its extras go by (see
/// [`planting`]).
///
/// A wood is of all ages: saplings and young trees where it is spreading,
/// mature trees through it, and here and there a veteran, broad and
/// thick-trunked. A grove spreads out from the trees that began it, so a
/// tree set beside another is a generation younger than it, on the whole,
/// and the youngest are at the grove's edges ([`Age::drawn`]). Before,
/// every tree was 0.3 to 0.5 of the patch's size in its kind's own
/// proportions, its trunk the usual for its height: the user found a
/// Randomized landscape's plants "all look very similar" (2026-11-22).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Age {
    Sapling,
    Young,
    Mature,
    Veteran,
}

impl Age {
    /// The age a throw from 0 to 1 gives a tree `generation` trees out
    /// from the one that began its grove: a sapling 15 times in 100, young
    /// 25, mature 45 and a veteran 15 for the first; each generation out
    /// shifts the throw by 0.12 towards the young, to three, where a
    /// sapling is half of them and none is a veteran.
    pub fn drawn(throw: f64, generation: u32) -> Age {
        let t = throw - 0.12 * generation.min(3) as f64;
        if t < 0.15 {
            Age::Sapling
        } else if t < 0.4 {
            Age::Young
        } else if t < 0.85 {
            Age::Mature
        } else {
            Age::Veteran
        }
    }

    /// Its height, as a share of `u` (see [`planting`]), the least and the
    /// most: a veteran about three times a sapling's, as an old oak of 25 m
    /// is to one of 8. They meet, so the heights run on without a gap.
    pub fn size(self) -> (f64, f64) {
        match self {
            Age::Sapling => (0.17, 0.25),
            Age::Young => (0.25, 0.34),
            Age::Mature => (0.34, 0.46),
            Age::Veteran => (0.46, 0.56),
        }
    }

    /// Its trunk's width, as a percentage of what is usual for its kind
    /// and height (Trunk width), the least and the most: a sapling's
    /// slender, a veteran's thick for its height, as a tree's girth goes on
    /// growing after its height has stopped.
    pub fn girth(self) -> (i32, i32) {
        match self {
            Age::Sapling => (75, 92),
            Age::Young => (88, 105),
            Age::Mature => (98, 118),
            Age::Veteran => (118, 150),
        }
    }

    /// How much wider for its height than its kind's proportions it is, on
    /// the whole: a young tree narrower, as it reaches up for the light,
    /// and a veteran grown out in the open broader.
    pub fn wider(self) -> f64 {
        match self {
            Age::Sapling => -0.07,
            Age::Young => -0.03,
            Age::Mature => 0.0,
            Age::Veteran => 0.08,
        }
    }
}

/// The least a landscape's tree may be tall: a sapling on a small lawn.
/// It was 40, where every kind is itself; at 34 a pine, a birch or a
/// palm is still one, with a little less of its detail.
pub const LEAST_TREE: f64 = 34.0;

/// What a landscape's plant of a kind may be, each its own about its
/// kind's: its height in cells; its width against its height, as a share
/// of its kind's proportions (its usual spread over its usual height);
/// its trunk's width, as Trunk width; and its fullness, count and bend
/// (see [`planting`]). The drawing in [`planting`] is held to these, and
/// a test holds every plant of every climate's landscapes to them
/// (`every_planted_plant_is_within_its_kinds_limits`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Limits {
    pub height: (f64, f64),
    pub aspect: (f64, f64),
    pub girth: (i32, i32),
    pub fullness: (i32, i32),
    pub count: (i32, i32),
    pub bend: (i32, i32),
    /// how far its ivy has grown or how long its vines are, where it has them (see [`ivy_growth`])
    pub growth: (i32, i32),
}

/// A kind's [`Limits`].
///
/// Fullness 35 under its kind's start and 25 over (a tree crowded among
/// others is the sparser, see [`grown_up`]), but the oak, the beech, the
/// willow and the kapok, 85 to 100: in scale with a lawn a tree is half
/// its usual size or less, and those are a trunk with a few tufts under
/// that. Count a third of its range to each side of its start (a pine of
/// four tiers, or a peony of nine blooms, is a setting someone chooses).
/// Bend 30 under its start and 45 over, which a palm's lean on a slope or
/// over water takes. Width for its height 0.75 to 1.32 of its kind's
/// proportions. A trunk 70 to 150% of the usual, for the kinds with one.
/// Ivy growth 10 to 100 and Vine length 30 to 85 (see [`ivy_growth`]), and
/// the setting's start for a kind with neither.
///
/// Where the landscape's [`Ranges`] say, those: every tree's height (each
/// kind had its own, an oak 34 to 130 and a kapok 100 to 190, until the
/// user asked for one least and most for all, 2026-11-23), the trunks, the
/// palms' lean and the ivy and vines.
pub fn limits(kind: Kind, ranges: &Ranges) -> Limits {
    let plant = kind.plant();
    let (fullness, count, bend) = plant.start;
    let wide = ((plant.count.1 - plant.count.0) / 3).max(1);
    let tall = plant.size.0;
    let trees = (ranges.tree[0] as f64, ranges.tree[1] as f64);
    let height = match kind {
        Kind::Kapok | Kind::Saguaro | Kind::Candelabra => trees,
        // (a yucca is a bush as well as a Joshua tree, whose height goes by the patch: see `found`)
        Kind::Yucca => (9.0f64.min(trees.0), 60.0f64.max(trees.1)),
        Kind::Liana => (30.0, 190.0),
        _ if plant.category == crate::tree::Category::Tree => jungle_heights(kind).unwrap_or(trees),
        _ if plant.category == crate::tree::Category::Fungi => (crate::tree::Tree::least_height(kind), (tall * 1.4).ceil()),
        _ => jungle_heights(kind).unwrap_or((9.0, tall.max(9.0))),
    };
    let full = matches!(kind, Kind::Oak | Kind::Beech | Kind::Willow | Kind::Kapok);
    Limits {
        height,
        aspect: (0.75, 1.32),
        girth: if crate::tree::Tree::has_trunk(kind) { (ranges.trunk[0], ranges.trunk[1]) } else { (100, 100) },
        fullness: if full { (85, 100) } else { ((fullness - 35).max(0), (fullness + 25).min(100)) },
        count: ((count - wide).max(plant.count.0), (count + wide).min(plant.count.1)),
        bend: if matches!(kind, Kind::Palm | Kind::DatePalm) { (ranges.lean[0], ranges.lean[1]) } else { ((bend - 30).max(0), (bend + 45).min(100)) },
        growth: match plant.climber {
            Some(crate::tree::Climber::Ivy) => (ranges.ivy[0], ranges.ivy[1]),
            Some(crate::tree::Climber::Vines) => (ranges.vines[0], ranges.vines[1]),
            None => (crate::tree::GROWTH.2, crate::tree::GROWTH.2),
        },
    }
}

/// How often a plant of a kind has its extras in a landscape, where it is
/// `age` (a tree) or of no age told (the rest), in `climate`: fruit on a
/// palm or a banana old enough to bear it, flowers on a share of the cacti
/// and succulents, berries on a box now and then, and a broadleaf tree bare
/// of leaves, as a dead or dying one stands in a wood: one in twelve of the
/// veterans and one in seventy of the rest, and in autumn as many again of
/// the deciduous, as the first to drop their leaves. Never a pine's star,
/// a bracket's stump of its own or anything else that is no part of a
/// wild plant.
pub(super) fn extras_share(kind: Kind, age: Option<Age>, climate: Climate) -> f64 {
    let old = matches!(age, None | Some(Age::Mature | Age::Veteran));
    match kind {
        Kind::Palm | Kind::DatePalm => if old { 0.45 } else if age == Some(Age::Young) { 0.15 } else { 0.0 },
        Kind::Banana => 0.35,
        Kind::Oak | Kind::Beech | Kind::Birch | Kind::Willow | Kind::ScotsPine | Kind::Kapok => {
            let dead = if age == Some(Age::Veteran) { 0.08 } else { 0.015 };
            let early = if climate == Climate::Autumn && !matches!(kind, Kind::ScotsPine | Kind::Kapok) { 0.08 } else { 0.0 };
            dead + early
        }
        Kind::Saguaro | Kind::Candelabra | Kind::Yucca => 0.25,
        Kind::Aloe | Kind::Barrel => 0.35,
        Kind::PricklyPear | Kind::OrganPipe => 0.3,
        Kind::Agave => 0.06,
        Kind::Boxwood => 0.12,
        _ => 0.0,
    }
}

/// How often a tree that carries ivy or vines and is big enough for them
/// has them in a landscape: ivy on over half the oaks, its picture, and
/// fewer of the others (a tree with ivy has no bracket fungus, liana or
/// orchid, which would grow through it, and those want trees too); vines on half the kapoks no liana of the landscape's
/// climbs; and a fifth more of the veterans, which have had longest.
pub(super) fn ivy_share(kind: Kind, age: Age) -> f64 {
    let share = match kind {
        Kind::Oak => 0.55,
        Kind::Kapok => 0.5,
        Kind::Beech => 0.4,
        Kind::ScotsPine => 0.35,
        Kind::Birch => 0.3,
        _ => 0.0,
    };
    share + if age == Age::Veteran { 0.2 } else { 0.0 }
}

/// How far a landscape's tree's ivy has grown, for a sapling, a young, a
/// mature and a veteran tree: the least and the most of its Ivy growth.
/// Ivy takes years to climb: a young tree's is a few strands low on the
/// trunk, a mature one's reaches its limbs, and an old oak is clad (see
/// `tree::climber`). Never 0, which is ivy just started.
const IVY_GROWTH: [(i32, i32); 4] = [(10, 40), (15, 55), (30, 80), (55, 100)];

/// The same for a kapok's vines, Vine length. Every kapok of a landscape
/// is 100 cells tall or more, and lianas reach its canopy from the start,
/// so the youngest's are already half grown; none hang to the ground at
/// 100, where they would run into the undergrowth under the tree.
const VINE_GROWTH: [(i32, i32); 4] = [(30, 60), (30, 65), (35, 80), (50, 85)];

/// How far the ivy of a tree of `kind` and `age` that has it has grown, or
/// how long its vines are: the least and the most (see [`IVY_GROWTH`] and
/// [`VINE_GROWTH`]), within its kind's [`limits`].
pub(super) fn ivy_growth(kind: Kind, age: Age, ranges: &Ranges) -> (i32, i32) {
    // (the table's own from its least to its most, laid over the landscape's Ivy growth or Vine length, which start as the table does)
    let (table, range) = match kind.plant().climber {
        Some(crate::tree::Climber::Vines) => (&VINE_GROWTH, ranges.vines),
        _ => (&IVY_GROWTH, ranges.ivy),
    };
    let (low, high) = (table[0].0 as f64, table[3].1 as f64);
    let on = |v: i32| between(range, (v as f64 - low) / (high - low)).round() as i32;
    (on(table[age as usize].0), on(table[age as usize].1))
}

/// A landscape's tree made the age it is (see [`Age`]), where it stands:
/// its trunk's width by its age; sparser of leaf where it is `crowded`
/// among other trees, in their shade; crookeder or droopier the older it
/// is, and a palm leaning on a `slope` and over water (`wet`), as palms
/// lean out to the light; and its extras by its age. Each held to its
/// kind's [`limits`]. Its ivy is drawn last, once what else grows on the
/// trees is known (see [`found`]). Its trunk and a palm's lean are within
/// the landscape's `ranges`: an age's trunk laid over Trunk width from a
/// sapling's least to a veteran's most, and a palm's lean over Palm lean
/// by the share of it that its slope and water add.
pub(super) fn grown_up(numbers: &mut Numbers, plant: &mut Planted, age: Age, crowded: usize, slope: f64, wet: bool, climate: Climate, ranges: &Ranges) {
    let limits = limits(plant.kind, ranges);
    if crate::tree::Tree::has_trunk(plant.kind) {
        let (least, most) = age.girth();
        plant.girth = girth_in(numbers.between(least as f64, most as f64), ranges);
    }
    plant.fullness = (plant.fullness - 6 * crowded.min(2) as i32).clamp(limits.fullness.0, limits.fullness.1);
    let lean = match plant.kind {
        // (as it was over the 75 points of Bend a palm had, 15 to 90, over the points of Palm lean)
        Kind::Palm | Kind::DatePalm => (slope * 60.0 + if wet { 15.0 } else { 0.0 }) * (limits.bend.1 - limits.bend.0) as f64 / 75.0,
        _ => (match age { Age::Sapling => -10.0, Age::Young => -4.0, Age::Mature => 0.0, Age::Veteran => 12.0 }) + slope * 25.0,
    };
    plant.bend = (plant.bend + lean.round() as i32).clamp(limits.bend.0, limits.bend.1);
    plant.extras = numbers.next() < extras_share(plant.kind, Some(age), climate);
}

/// A trunk drawn as Trunk width from a sapling's least to a veteran's most
/// (see [`Age::girth`]), laid over the landscape's own Trunk width range,
/// which starts as that does.
pub(super) fn girth_in(drawn: f64, ranges: &Ranges) -> i32 {
    let (low, high) = (crate::grass::GIRTH.0 as f64, crate::grass::GIRTH.1 as f64);
    between(ranges.trunk, (drawn - low) / (high - low)).round() as i32
}
