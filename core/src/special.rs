//! Bricks that are not corner masks: the pole, the round and octagonal
//! bricks, and the two rounded microbricks.
//!
//! Every brick the fitters lay is one of the game's micro-wedges, the hull
//! of some corners of its box (see [`crate::shapes`]). The bricks here are
//! not: a pole is round, an octagonal elbow bends. No fitter chooses them.
//! A part of a design that is known to be round (a table's leg, a stool's
//! seat, a lamp's stem) asks for one by name, as furniture does through
//! `Lay::pole` and `Lay::disc`.
//!
//! # How a brick carries one
//!
//! A [`CellBrick`] has a field [`Special`] beside its mask: none for every
//! fitted brick, or which game brick this is and how it is turned. Its mask
//! is then [`CUBE`] and its box is the brick's box. The other way, a second
//! list of special bricks beside the corner bricks of every build (the
//! first design, in docs/plan/furniture.md Part 1), was set aside: every
//! pipeline that carries bricks (colour, joins, the exporter, copy and
//! paste, the reports) would have had to carry two lists in step, and one
//! that forgot the second would drop the round bricks without a word. In
//! one list they go wherever bricks go, every list kept in step with the
//! bricks (a form's colour numbers, the furniture's lamps) stays in step,
//! and code that knows nothing of them sees a box: the honest bound of the
//! brick for overlaps, joins and the game's refusal of two boxes that share
//! room. The two bytes sit in what was padding, so a brick is still 28 bytes.
//!
//! Code that cuts a brick into smaller ones builds the pieces as plain
//! cubes, so a pole cut by a join becomes cubes and never a short piece
//! that still calls itself a pole. Code that must know (the mesh, the
//! exporter, a blend's cutting) asks [`Special::piece`].
//!
//! # The bricks
//!
//! Sizes are in cells, which is the game's half-extent in units. The fixed
//! bricks' sizes are the game's own half-extents (`brdb`'s
//! `assets::brick_sizes`), and agree with where the user's prefab of them
//! (2026-11-18) stands each on one floor.
//!
//! | Piece | Assets | Size (x, y, z in its own frame) |
//! |---|---|---|
//! | [`Piece::Pole`] | `PB_DefaultPole` | any: x and y across (they may differ), z along |
//! | [`Piece::Round`] | `B_1x1_Round`, `B_1x1F_Round`, `B_2x2_Round`, `B_2x2F_Round` | 5 or 10 across, 6 tall or a plate 2 |
//! | [`Piece::Octo`] | `B_1x_Octo`, `B_2x_Octo`, `B_1x1F_Octo`, `B_2x2F_Octo` | cubes of 5 and 10, plates 5 by 5 and 10 by 10, 2 tall |
//! | [`Piece::Elbow`] | `B_1x_Octo_90Deg`, `B_2x_Octo_90Deg` | cubes of 5 and 10 |
//! | [`Piece::Tee`] | `B_1x_Octo_T`, `B_2x_Octo_T` | cubes of 5 and 10 |
//! | [`Piece::Converter`] | `B_2x2F_Octo_Converter_Inv` | 10 by 10 by 2 |
//! | [`Piece::RoundHalf`] | `PB_DefaultMicroRoundHalf` | any |
//! | [`Piece::RoundCorner`] | `PB_DefaultMicroRoundCorner` | any |
//! | [`Piece::DishRound`] | `BP_RoundPlate` | studs across, 2 tall |
//! | [`Piece::DishSquare`] | `BP_SquarePlate` | studs across, 2 tall |
//! | [`Piece::Lattice`] | `BP_LatticeThin` | studs across, 1 tall |
//!
//! Each piece's shape in its own frame (the brick unturned, its box from 0
//! to 1 each way) is in [`Profile::inside`]. The pole and the two rounded
//! microbricks are the game's: a pole's section is an ellipse across x and
//! y, its length along z; the rounded half is half an ellipse with its flat
//! side on the low x face and its curve reaching the high x face; the
//! rounded corner a quarter of an ellipse whose centre is the low x, low y
//! edge. The fixed bricks have no size to tell their shape by. A round
//! brick is taken to be a plain cylinder up its z (its studs are not
//! modelled; the editor draws the game's stud marks on its ends instead,
//! see [`Profile::studs`]),
//! an octagonal piece a regular octagon with flats on the sides of its box.
//! The octagonal elbow and T are taken to be pipe fittings, each with an
//! arm out through the low z face (the face that stands on studs) and the
//! others through the high y face and, for the T, the high z face: the
//! user's prefab has an elbow and a T, turned 180 and 0 degrees, meeting
//! face to face along y, which arms along y explain. The converter is taken
//! to go from the octagon at its foot to the full square at its top.
//! Those four are the guesses here, and each is one entry of
//! [`Profile::inside`] to change.
//!
//! The 1x1 round brick and plate are not plain cylinders. The user
//! pointed out (2026-11-18), with pictures from the game, that "the 1x1
//! Round brick has an indent at the bottom, and the 1x1f round has a lip
//! at the top, like the LEGO equivalents". Their proportions are those of
//! the LEGO parts as the LDraw parts library models them
//! (https://library.ldraw.org, parts under CC BY 2.0), at a cell to 4 LDraw
//! units (a stud is 20 units and 5 cells):
//!
//! - the brick, LDraw's 3062b (Brick 1 x 1 Round), stands on a band 16
//!   units across and 5 of its 24 tall, under the full 20 across: [`FOOT`]
//!   of its height and [`NARROW`] of its width;
//! - the plate, LDraw's 6141 (Plate 1 x 1 Round, which 4073 now names),
//!   carries a stud 12 units across. The user found the lip a little
//!   narrow beside the game's (2026-11-18), so [`LIP`] is 13 units of the
//!   20, 3.25 cells; 3.5 was judged too wide before. The game's
//!   plate holds the stud inside its box of 2 cells, so the disc is the
//!   lower half of the box ([`BODY`]) and the stud the upper, as the
//!   user's picture of it shows.
//!
//! The 2x2 round brick and plate are plain cylinders, a piece of their own
//! ([`Piece::RoundWide`]): LDraw's 6143 (Brick 2 x 2 Round) runs the full
//! width to its foot, and its 4032 (Plate 2 x 2 Round) is a plain disc,
//! its four studs above its box.
//!
//! The dining plates and the thin lattice are composed by the game from
//! parts as they are resized: see [`crate::plates`] for their shapes and
//! parts, and [`each_drawn`] for how a brick of one is drawn.
//!
//! The studded brick and plate, the ramp and the ramp's inner corner are
//! resized in studs and plates, and a ramp's flat and lip keep their size
//! as it is resized: see [`crate::studded`].

use crate::shapes::{compose, CellBrick, ORIENT};
use std::sync::OnceLock;

/// A game brick that is not a corner mask.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
#[repr(u8)]
pub enum Piece {
    /// the game's resizable pole: any length, any size across
    Pole,
    /// a fixed round brick or round plate
    Round,
    /// a fixed straight octagonal piece, or the octagonal plate
    Octo,
    /// a fixed octagonal elbow (the game's "90Deg")
    Elbow,
    /// a fixed octagonal T
    Tee,
    /// the fixed plate from an octagon to a square
    Converter,
    /// the resizable rounded microbrick that is half an ellipse across
    RoundHalf,
    /// the resizable rounded microbrick that is a quarter of an ellipse across
    RoundCorner,
    /// a fixed round plate: a disc with a smaller one on top of it
    RoundPlate,
    /// a fixed 2x2 round brick or plate: a plain cylinder
    RoundWide,
    /// the resizable round dining plate, a dish (see [`crate::plates`])
    DishRound,
    /// the resizable square dining plate, a dish
    DishSquare,
    /// the resizable thin lattice, a ring a stud
    Lattice,
    /// the game's studded brick or plate, resized in studs and plates (see [`crate::studded`])
    Studded,
    /// the game's studded ramp: a stud of flat top, then a slope down to a lip
    Ramp,
    /// the game's ramp inner corner: two ramps at right angles, joined
    RampCorner,
}

pub const PIECES: [Piece; 16] = [Piece::Pole, Piece::Round, Piece::Octo, Piece::Elbow, Piece::Tee, Piece::Converter, Piece::RoundHalf, Piece::RoundCorner, Piece::RoundPlate, Piece::RoundWide, Piece::DishRound, Piece::DishSquare, Piece::Lattice, Piece::Studded, Piece::Ramp, Piece::RampCorner];

/// How much of a round brick's height its narrower foot is, and how much
/// of its width; how much of a round plate's height is its disc, and how
/// much of its width the lip on top of the disc is. (See the module's notes.)
// (FOOT is on no point where `tables` samples a shape, (k + 1/2) / 9, where rounding could tell a shape from its mirror image; BODY is on one exactly, 4.5 / 9, which a mirror image meets at the same value)
pub const FOOT: f64 = 5.0 / 24.0;
pub const NARROW: f64 = 16.0 / 20.0;
pub const BODY: f64 = 0.5;
pub const LIP: f64 = 13.0 / 20.0;

/// The shape a piece is, in its own frame. Two pieces of one shape are
/// drawn alike; a pole and a 2x2 round brick are both cylinders, but are
/// two profiles because only the brick has stud marks on its ends.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
#[repr(u8)]
pub enum Profile {
    Cylinder,
    Octagon,
    Elbow,
    Tee,
    Converter,
    Half,
    Corner,
    /// a cylinder on a narrower foot: a round brick
    Footed,
    /// a disc with a narrower disc on top: a round plate
    Lipped,
    /// a 2x2 round brick or plate: a cylinder as a pole is, but with the
    /// game's stud marks on its ends, which a pole has not
    Wide,
    // The composed plates (see `crate::plates`): each whole, as the piece
    // is at 2x2 studs, and the parts it is drawn in at other sizes. Last,
    // so that every look before them keeps its number.
    /// the round dining plate's whole dish
    DishRound,
    /// the square dining plate's whole dish
    DishSquare,
    /// the thin lattice's four rings, as it is at 2x2
    Lattice,
    /// a quarter of the round dish, the plate's middle at its low x, low y edge
    DishRoundCorner,
    /// a quarter of the square dish, likewise
    DishSquareCorner,
    /// the round dish's section pushed along y, the middle on its low x side
    DishRoundEdge,
    /// the square dish's section pushed along y, likewise
    DishSquareEdge,
    /// either dish's floor, where it stretches between the edges
    DishMiddle,
    /// one stud's lattice ring
    LatticeRing,
    // The studded bricks (see `crate::studded`), last again so that every
    // look before them keeps its number: the brick, the ramp and the
    // corner whole, and the parts a ramp or a corner is drawn in at sizes
    // other than its least.
    /// the studded brick or plate: a box with studs on top and inlets under it
    Studded,
    /// a ramp at its least size, a stud of flat and a stud of slope
    Ramp,
    /// a ramp's inner corner at its least size
    RampCorner,
    /// a ramp's flat: a studded box whose high x side meets the slope
    RampFlat,
    /// a corner's second flat, along its low y side: its low x side meets the first flat, its high y side the valley
    CornerFlat,
    /// the lip under a ramp's slope: its low x side meets the flat, its top the slope
    RampLip,
    /// the lip under a corner's valley: its low x and low y sides meet the flats
    CornerLip,
    /// a ramp's slope, from its top at its low x side to its foot at its high x side
    RampSlope,
    /// a corner's valley: two slopes, from its low x and low y sides, falling to its high x, high y corner
    RampValley,
}

pub const PROFILES: [Profile; 28] = [
    Profile::Cylinder, Profile::Octagon, Profile::Elbow, Profile::Tee, Profile::Converter, Profile::Half, Profile::Corner, Profile::Footed, Profile::Lipped, Profile::Wide,
    Profile::DishRound, Profile::DishSquare, Profile::Lattice, Profile::DishRoundCorner, Profile::DishSquareCorner, Profile::DishRoundEdge, Profile::DishSquareEdge, Profile::DishMiddle, Profile::LatticeRing,
    Profile::Studded, Profile::Ramp, Profile::RampCorner, Profile::RampFlat, Profile::CornerFlat, Profile::RampLip, Profile::CornerLip, Profile::RampSlope, Profile::RampValley,
];

/// How far the diagonal flats of a regular octagon in a square from -1 to
/// 1 each way are from its middle, as |x| + |y|: its corners are at
/// (1, √2 - 1) and the like, so the flats are 2(√2 - 1) long, as the four
/// on the square's sides are.
pub const OCTAGON: f64 = std::f64::consts::SQRT_2;

impl Piece {
    pub fn profile(self) -> Profile {
        match self {
            Piece::Pole => Profile::Cylinder,
            Piece::RoundWide => Profile::Wide,
            Piece::Round => Profile::Footed,
            Piece::RoundPlate => Profile::Lipped,
            Piece::Octo => Profile::Octagon,
            Piece::Elbow => Profile::Elbow,
            Piece::Tee => Profile::Tee,
            Piece::Converter => Profile::Converter,
            Piece::RoundHalf => Profile::Half,
            Piece::RoundCorner => Profile::Corner,
            Piece::DishRound => Profile::DishRound,
            Piece::DishSquare => Profile::DishSquare,
            Piece::Lattice => Profile::Lattice,
            Piece::Studded => Profile::Studded,
            Piece::Ramp => Profile::Ramp,
            Piece::RampCorner => Profile::RampCorner,
        }
    }

    /// Whether the game composes it from parts as it is resized (see [`crate::plates`]).
    pub fn composed(self) -> bool {
        matches!(self, Piece::DishRound | Piece::DishSquare | Piece::Lattice)
    }

    /// Whether it is one of the studded bricks, resized in studs and plates (see [`crate::studded`]).
    pub fn studded(self) -> bool {
        matches!(self, Piece::Studded | Piece::Ramp | Piece::RampCorner)
    }

    /// What it is called in a report or a message.
    pub fn name(self) -> &'static str {
        match self {
            Piece::Pole => "pole",
            Piece::Round => "round brick",
            Piece::Octo => "octagonal brick",
            Piece::Elbow => "octagonal elbow",
            Piece::Tee => "octagonal T",
            Piece::Converter => "octagonal converter",
            Piece::RoundHalf => "rounded half",
            Piece::RoundCorner => "rounded corner",
            Piece::RoundPlate => "round plate",
            Piece::RoundWide => "2x2 round brick",
            Piece::DishRound => "round dining plate",
            Piece::DishSquare => "square dining plate",
            Piece::Lattice => "thin lattice",
            Piece::Studded => "studded brick",
            Piece::Ramp => "ramp",
            Piece::RampCorner => "ramp inner corner",
        }
    }
}

/// Whether a point in a square from -1 to 1 each way is inside the regular
/// octagon that fills it with flats on its sides.
fn octagon(a: f64, b: f64) -> bool {
    a.abs() <= 1.0 && b.abs() <= 1.0 && a.abs() + b.abs() <= OCTAGON
}

impl Profile {
    /// Whether a point of the box, each coordinate 0 to 1, is inside the
    /// shape in its own frame (see the module's notes for each).
    pub fn inside(self, [x, y, z]: [f64; 3]) -> bool {
        // (the same point measured from the box's middle, -1 to 1)
        let (a, b, c) = (2.0 * x - 1.0, 2.0 * y - 1.0, 2.0 * z - 1.0);
        match self {
            Profile::Cylinder | Profile::Wide => a * a + b * b <= 1.0,
            Profile::Octagon => octagon(a, b),
            // Two arms, out through the low z face and the high y face,
            // meeting on the plane between them as a mitred pipe bend
            // does: below the plane the upright arm, beyond it the arm
            // along y. (On the plane both sections are the same octagon.)
            Profile::Elbow => if y + z <= 1.0 { octagon(a, b) } else { octagon(a, c) },
            // A straight run up z with a branch out through the high y
            // face; each point belongs to the arm it is most along.
            Profile::Tee => if b >= c.abs() { octagon(a, c) } else { octagon(a, b) },
            // the octagon at its foot widening to the whole square at its top
            Profile::Converter => a.abs() <= 1.0 && b.abs() <= 1.0 && a.abs() + b.abs() <= OCTAGON + (2.0 - OCTAGON) * z,
            Profile::Half => x * x + b * b <= 1.0,
            Profile::Corner => x * x + y * y <= 1.0,
            Profile::Footed => a * a + b * b <= if z < FOOT { NARROW * NARROW } else { 1.0 },
            Profile::Lipped => a * a + b * b <= if z < BODY { 1.0 } else { LIP * LIP },
            Profile::DishRound | Profile::DishSquare | Profile::Lattice | Profile::DishRoundCorner | Profile::DishSquareCorner | Profile::DishRoundEdge | Profile::DishSquareEdge | Profile::DishMiddle | Profile::LatticeRing => crate::plates::inside(self, [x, y, z]),
            Profile::Studded | Profile::Ramp | Profile::RampCorner | Profile::RampFlat | Profile::CornerFlat | Profile::RampLip | Profile::CornerLip | Profile::RampSlope | Profile::RampValley => crate::studded::inside(self, [x, y, z]),
        }
    }

    /// Whether it is a composed plate or one of its parts (see [`crate::plates`]).
    pub fn composed(self) -> bool {
        (Profile::DishRound as usize..Profile::Studded as usize).contains(&(self as usize))
    }

    /// Whether it is a studded brick or a part of one (see [`crate::studded`]).
    pub fn studded(self) -> bool {
        self as usize >= Profile::Studded as usize
    }

    /// Whether its top carries the game's studs and its underside the
    /// inlets, one for every stud across, however large the brick: the
    /// studded brick, and a ramp's or a corner's flats. A lip has the
    /// inlets under it and no top that shows. (The round bricks' marks
    /// are a fixed count, see [`Profile::studs`].)
    pub fn stud_faces(self) -> bool {
        matches!(self, Profile::Studded | Profile::Ramp | Profile::RampCorner | Profile::RampFlat | Profile::CornerFlat | Profile::RampLip | Profile::CornerLip)
    }

    /// Whether its sloped faces carry the game's speckled texture (a fine
    /// grain of specks, see the editor's brick.frag): a ramp's slope.
    pub fn dotted(self) -> bool {
        matches!(self, Profile::Ramp | Profile::RampCorner | Profile::RampSlope | Profile::RampValley)
    }

    /// How many of the game's studs its ends are across, for the marks
    /// the editor draws on them (see the editor's `mesh::special_mesh`);
    /// `None` for a piece with no stud marks. Only the round bricks and
    /// plates, 1x1 and 2x2, have them: the user asked for them there alone
    /// (2026-11-18), where the game shows them and a plain disc looks
    /// unfinished. Poles and microbricks have none. Each
    /// is made at one size across (5 or 10 cells, see the table above), so
    /// the count goes by the profile and not by the brick's size.
    pub fn studs(self) -> Option<u32> {
        match self {
            Profile::Footed | Profile::Lipped => Some(1),
            Profile::Wide => Some(2),
            _ => None,
        }
    }

    /// How much of its box the shape fills.
    pub fn share(self) -> f64 {
        // (the square's corners the octagon cuts off are triangles of legs 2 - √2, in a box of side 2)
        let cut = (2.0 - OCTAGON) * (2.0 - OCTAGON);
        match self {
            // a circle, half of one in a box half as deep, and a quarter in a box a quarter the size
            Profile::Cylinder | Profile::Wide | Profile::Half | Profile::Corner => std::f64::consts::FRAC_PI_4,
            Profile::Footed => std::f64::consts::FRAC_PI_4 * (FOOT * NARROW * NARROW + 1.0 - FOOT),
            Profile::Lipped => std::f64::consts::FRAC_PI_4 * (BODY + (1.0 - BODY) * LIP * LIP),
            // a mitred bend is the octagon all along its two arms: what the bend leaves out on one side of the mitre it puts in on the other
            Profile::Octagon | Profile::Elbow => 1.0 - cut / 2.0,
            // the corners cut shrink to nothing at its top as (1 - z) squared, whose mean is a third
            Profile::Converter => 1.0 - cut / 6.0,
            Profile::Tee => tee_share(),
            _ if self.studded() => crate::studded::share(self),
            _ => crate::plates::share(self),
        }
    }
}

/// A T's share of its box. Each of its three parts is the octagon pushed
/// along an axis and cut by its mitres, so its volume is the octagon's
/// width summed along one axis and then another: the lower half of the
/// run holds the octagon below `1 - z` at each height `z`, the upper half
/// below `z`, and the branch, at each height, the octagon's width from
/// the mitres out to the box's side. Summed once, in steps of a millionth.
fn tee_share() -> f64 {
    static SHARE: OnceLock<f64> = OnceLock::new();
    *SHARE.get_or_init(|| {
        let c = (2.0 - OCTAGON) / 2.0;
        // the octagon's width at height `y`, and its area below `h`
        let width = |y: f64| 1.0 - 2.0 * (c - y).max(y - (1.0 - c)).max(0.0);
        let sum = |from: f64, to: f64, f: &dyn Fn(f64) -> f64| {
            const STEPS: usize = 4000;
            let step = (to - from) / STEPS as f64;
            (0..STEPS).map(|k| f(from + (k as f64 + 0.5) * step)).sum::<f64>() * step
        };
        let below = |h: f64| sum(0.0, h, &width);
        let low = sum(0.0, 0.5, &|z| below(1.0 - z));
        let high = sum(0.5, 1.0, &|z| below(z));
        let branch = sum(0.0, 1.0, &|z| width(z) * (1.0 - z.max(1.0 - z)));
        low + high + branch
    })
}

/// One game brick a piece may be written as.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Asset {
    pub name: &'static str,
    pub piece: Piece,
    /// its size in its own frame if it is a fixed (basic) brick; `None` for a resizable one
    pub size: Option<[i32; 3]>,
}

const fn fixed(name: &'static str, piece: Piece, size: [i32; 3]) -> Asset {
    Asset { name, piece, size: Some(size) }
}

/// Every brick of this module the editor writes, and reads back.
pub const ASSETS: [Asset; 19] = [
    Asset { name: "PB_DefaultPole", piece: Piece::Pole, size: None },
    fixed("B_1x1_Round", Piece::Round, [5, 5, 6]),
    fixed("B_1x1F_Round", Piece::RoundPlate, [5, 5, 2]),
    fixed("B_2x2_Round", Piece::RoundWide, [10, 10, 6]),
    fixed("B_2x2F_Round", Piece::RoundWide, [10, 10, 2]),
    fixed("B_1x_Octo", Piece::Octo, [5, 5, 5]),
    fixed("B_2x_Octo", Piece::Octo, [10, 10, 10]),
    fixed("B_1x1F_Octo", Piece::Octo, [5, 5, 2]),
    fixed("B_2x2F_Octo", Piece::Octo, [10, 10, 2]),
    fixed("B_1x_Octo_90Deg", Piece::Elbow, [5, 5, 5]),
    fixed("B_2x_Octo_90Deg", Piece::Elbow, [10, 10, 10]),
    fixed("B_1x_Octo_T", Piece::Tee, [5, 5, 5]),
    fixed("B_2x_Octo_T", Piece::Tee, [10, 10, 10]),
    fixed("B_2x2F_Octo_Converter_Inv", Piece::Converter, [10, 10, 2]),
    Asset { name: "PB_DefaultMicroRoundHalf", piece: Piece::RoundHalf, size: None },
    Asset { name: "PB_DefaultMicroRoundCorner", piece: Piece::RoundCorner, size: None },
    Asset { name: "PB_DefaultBrick", piece: Piece::Studded, size: None },
    Asset { name: "PB_DefaultRamp", piece: Piece::Ramp, size: None },
    Asset { name: "PB_DefaultRampInnerCorner", piece: Piece::RampCorner, size: None },
];

/// The orientations that lay a piece's own z along world x, y and z, upright
/// and unturned about it: for a pole along an axis. X+ turned 270 is the
/// one the user's round window lays its pole at (2026-11-18).
pub const ALONG: [u8; 3] = [3, 8, crate::shapes::UPRIGHT];

/// Which of a fixed round brick and a pole to lay for an upright round part
/// of size `ext`: the user's question 30, not yet answered, so this is the
/// default the bricks phase chose (2026-11-18), kept here in one place.
///
/// A design asks for what it means. A post, a leg or a stem of any length
/// is a pole (`post`), even where its size is exactly a round brick's: one
/// look all along a post, and a post the same brick at every length. A
/// seat, a foot or a top that is a round slab (`!post`) is the fixed round
/// brick or plate where one is exactly its size, and a pole otherwise.
pub fn round_for(ext: [i32; 3], post: bool) -> Piece {
    let fits = |piece: Piece| Special::new(piece, crate::shapes::UPRIGHT).asset(ext).is_some();
    match [Piece::Round, Piece::RoundPlate, Piece::RoundWide].into_iter().find(|p| !post && fits(*p)) {
        Some(piece) => piece,
        None => Piece::Pole,
    }
}

/// The upright orientation that turns a rounded corner (or half) so that
/// its solid side is towards the high x side if `inner[0]` and the high y
/// side if `inner[1]`, and its curve the other way: the corner of a ring
/// rounded on the outside.
pub fn upright_towards(piece: Piece, inner: [bool; 2]) -> u8 {
    let side = |high: bool| if high { 0.9 } else { 0.1 };
    (16..20).find(|&o| Special::new(piece, o).inside([side(inner[0]), side(inner[1]), 0.5]) && !Special::new(piece, o).inside([side(!inner[0]), side(!inner[1]), 0.5])).unwrap_or(crate::shapes::UPRIGHT)
}

/// A brick that is not a corner mask, or none: which piece, and which of
/// the game's 24 orientations it is turned to (see `shapes::ORIENT`), in
/// two bytes. 0 is none; every other value is `1 + piece * 24 + orientation`.
/// (One byte held ten pieces; the composed plates made it thirteen. Two
/// still sit in what was padding: a brick is still 28 bytes.)
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Default, PartialOrd, Ord)]
pub struct Special(u16);

impl Special {
    /// A corner-mask brick.
    pub const NONE: Special = Special(0);

    pub const fn new(piece: Piece, orientation: u8) -> Special {
        Special(1 + piece as u16 * 24 + (orientation % 24) as u16)
    }

    pub fn is_none(self) -> bool {
        self.0 == 0
    }

    pub fn piece(self) -> Option<Piece> {
        self.0.checked_sub(1).and_then(|v| PIECES.get(v as usize / 24).copied())
    }

    /// Its orientation: how its own frame lies in the world.
    pub fn orientation(self) -> u8 {
        (self.0.saturating_sub(1) % 24) as u8
    }

    /// The same brick once its form is turned by `turn`: its own frame goes
    /// where the form's does.
    pub fn turned(self, turn: u8) -> Special {
        match self.piece() {
            Some(piece) => Special::new(piece, compose(self.orientation(), turn)),
            None => self,
        }
    }

    /// The same brick mirrored along world axis `axis`. Every piece has a
    /// plane of symmetry, so its mirror image is the same piece turned:
    /// the first orientation whose shape is the mirror image's.
    pub fn mirrored(self, axis: usize) -> Special {
        match self.piece() {
            Some(piece) => Special::new(piece, tables().mirror[piece.profile() as usize][self.orientation() as usize][axis % 3]),
            None => self,
        }
    }

    /// Its size in its own frame, for a box of `ext` in the world.
    pub fn local_size(self, ext: [i32; 3]) -> [i32; 3] {
        let perm = ORIENT[self.orientation() as usize].perm;
        let mut size = [0; 3];
        for i in 0..3 {
            size[perm[i] as usize] = ext[i];
        }
        size
    }

    /// The game brick that is this piece in a box of `ext`: a fixed one
    /// whose size it is, or the resizable one. `None` where no brick of the
    /// game is that size.
    pub fn asset(self, ext: [i32; 3]) -> Option<&'static Asset> {
        let piece = self.piece()?;
        let size = self.local_size(ext);
        if size.iter().any(|s| *s < 1) {
            return None;
        }
        ASSETS.iter().find(|a| a.piece == piece && a.size.is_none_or(|fixed| fixed == size))
    }

    /// Whether a point of its box in the world, each coordinate 0 to 1, is inside it.
    pub fn inside(self, t: [f64; 3]) -> bool {
        let Some(piece) = self.piece() else { return true };
        piece.profile().inside(local(self.orientation(), t))
    }

    /// How far `p` is from it, standing in the box from `min` that is
    /// `ext` in cells: negative inside. Its sign is exact and it is never
    /// more than the true distance, as `furniture::brick_distance` is for a
    /// sloped piece, which is what joining a piece to another form needs.
    ///
    /// Each shape is the meeting of a few conditions on the point in its own
    /// frame, a flat face or an ellipse across two axes, and the shapes that
    /// bend are a few such parts joined. A flat face's distance is exact. An
    /// ellipse's is its equation's value times its lesser radius, which is
    /// no more than the true distance on either side, since the value
    /// changes by at most one part in the lesser radius for each cell moved.
    /// The furthest outside any condition of a part is no more than the
    /// distance to the part, and the nearest part no more than the distance
    /// to them all.
    pub fn distance(self, min: [i32; 3], ext: [i32; 3], p: [f64; 3]) -> f64 {
        let t = [0, 1, 2].map(|k| (p[k] - min[k] as f64) / ext[k].max(1) as f64);
        let Some(piece) = self.piece() else {
            let q = [0, 1, 2].map(|k| (t[k] - 0.5).abs() * ext[k] as f64 - ext[k] as f64 / 2.0);
            return q.iter().map(|v| v.max(0.0) * v.max(0.0)).sum::<f64>().sqrt() + q.iter().copied().fold(f64::MIN, f64::max).min(0.0);
        };
        let u = local(self.orientation(), t);
        let s = self.local_size(ext).map(|v| v.max(1) as f64);
        // a flat face: `c . u <= d` in the frame of a unit box, by how far in cells
        let flat = |c: [f64; 3], d: f64| (c[0] * u[0] + c[1] * u[1] + c[2] * u[2] - d) / ((c[0] / s[0]).powi(2) + (c[1] / s[1]).powi(2) + (c[2] / s[2]).powi(2)).sqrt();
        // an ellipse across axes `i` and `j`, its middle at `m` and its radii `r` in the unit box's frame
        let ellipse = |i: usize, j: usize, m: [f64; 2], r: [f64; 2]| ((((u[i] - m[0]) / r[0]).powi(2) + ((u[j] - m[1]) / r[1]).powi(2)).sqrt() - 1.0) * (r[0] * s[i]).min(r[1] * s[j]);
        // the box itself: each side of it along `axes`, and the slab between `from` and `to` along the others
        let slab = |k: usize, from: f64, to: f64| flat([0, 1, 2].map(|n| -((n == k) as i32 as f64)), -from).max(flat([0, 1, 2].map(|n| (n == k) as i32 as f64), to));
        // a regular octagon across axes `i` and `j`, filling the unit square
        let octagon = |i: usize, j: usize| {
            let mut d = slab(i, 0.0, 1.0).max(slab(j, 0.0, 1.0));
            for (a, b) in [(1.0, 1.0), (1.0, -1.0), (-1.0, 1.0), (-1.0, -1.0)] {
                // |2u_i - 1| + |2u_j - 1| <= √2, one quarter at a time: 2a u_i + 2b u_j <= √2 + a + b
                let mut c = [0.0; 3];
                (c[i], c[j]) = (2.0 * a, 2.0 * b);
                d = d.max(flat(c, OCTAGON + a + b));
            }
            d
        };
        match piece.profile() {
            Profile::Cylinder | Profile::Wide => ellipse(0, 1, [0.5, 0.5], [0.5, 0.5]).max(slab(2, 0.0, 1.0)),
            Profile::Octagon => octagon(0, 1).max(slab(2, 0.0, 1.0)),
            Profile::Elbow => {
                // the upright arm below the mitre, the arm along y beyond it
                let up = octagon(0, 1).max(slab(2, 0.0, 1.0)).max(flat([0.0, 1.0, 1.0], 1.0));
                let out = octagon(0, 2).max(slab(1, 0.0, 1.0)).max(flat([0.0, -1.0, -1.0], -1.0));
                up.min(out)
            }
            Profile::Tee => {
                // the run up z in two halves, and the branch along y, each where it is the arm a point is most along
                let low = octagon(0, 1).max(slab(2, 0.0, 0.5)).max(flat([0.0, 1.0, 1.0], 1.0));
                let high = octagon(0, 1).max(slab(2, 0.5, 1.0)).max(flat([0.0, 1.0, -1.0], 0.0));
                let out = octagon(0, 2).max(slab(1, 0.0, 1.0)).max(flat([0.0, -1.0, 1.0], 0.0)).max(flat([0.0, -1.0, -1.0], -1.0));
                low.min(high).min(out)
            }
            Profile::Converter => {
                let mut d = slab(0, 0.0, 1.0).max(slab(1, 0.0, 1.0)).max(slab(2, 0.0, 1.0));
                for (a, b) in [(1.0, 1.0), (1.0, -1.0), (-1.0, 1.0), (-1.0, -1.0)] {
                    // |2x - 1| + |2y - 1| <= √2 + (2 - √2) z
                    d = d.max(flat([2.0 * a, 2.0 * b, -(2.0 - OCTAGON)], OCTAGON + a + b));
                }
                d
            }
            Profile::Half => ellipse(0, 1, [0.0, 0.5], [1.0, 0.5]).max(slab(0, 0.0, 1.0)).max(slab(2, 0.0, 1.0)),
            Profile::Corner => ellipse(0, 1, [0.0, 0.0], [1.0, 1.0]).max(slab(0, 0.0, 1.0)).max(slab(1, 0.0, 1.0)).max(slab(2, 0.0, 1.0)),
            // (two cylinders one on the other, the nearer of them)
            Profile::Footed => ellipse(0, 1, [0.5, 0.5], [0.5 * NARROW, 0.5 * NARROW]).max(slab(2, 0.0, FOOT)).min(ellipse(0, 1, [0.5, 0.5], [0.5, 0.5]).max(slab(2, FOOT, 1.0))),
            Profile::Lipped => ellipse(0, 1, [0.5, 0.5], [0.5, 0.5]).max(slab(2, 0.0, BODY)).min(ellipse(0, 1, [0.5, 0.5], [0.5 * LIP, 0.5 * LIP]).max(slab(2, BODY, 1.0))),
            Profile::Studded => slab(0, 0.0, 1.0).max(slab(1, 0.0, 1.0)).max(slab(2, 0.0, 1.0)),
            // A ramp at its true size, a stud of flat and a cell of lip:
            // the flat's box, or the box beyond it under the slope's
            // plane. The corner is the ramp along x and the ramp along y.
            Profile::Ramp | Profile::RampCorner => {
                let ramp = |a: usize| {
                    // (a box shorter than the game makes a ramp, as a test may ask of it, is all flat)
                    let (fx, lz) = ((crate::studded::STUD as f64 / s[a]).min(1.0), crate::studded::LIP as f64 / s[2]);
                    let b = 1 - a;
                    let flat_part = slab(a, 0.0, fx).max(slab(b, 0.0, 1.0)).max(slab(2, 0.0, 1.0));
                    // (the slope: z <= 1 - (1 - lz)(u - fx)/(1 - fx), as c . u <= d)
                    let mut c = [0.0; 3];
                    (c[a], c[2]) = ((1.0 - lz) / (1.0 - fx).max(1e-9), 1.0);
                    let under = slab(a, fx, 1.0).max(slab(b, 0.0, 1.0)).max(slab(2, 0.0, 1.0)).max(flat(c, 1.0 + c[a] * fx));
                    flat_part.min(under)
                };
                if piece.profile() == Profile::Ramp { ramp(0) } else { ramp(0).min(ramp(1)) }
            }
            // The composed plates are placed in a Bricks form, which joins
            // nothing and which nothing joins, so no join asks this of
            // them. A coarse answer keeps to the promise: inside, barely
            // inside; outside, the box's distance, which is never more
            // than the true one, as the shape is within its box.
            profile => match u.iter().all(|v| (0.0..=1.0).contains(v)) && profile.inside(u) {
                true => -1e-10,
                false => slab(0, 0.0, 1.0).max(slab(1, 0.0, 1.0)).max(slab(2, 0.0, 1.0)).max(1e-10),
            },
        }
    }

    /// How much of its box it fills; all of it for a corner-mask brick's
    /// own reckoning (see `CellBrick::volume`).
    pub fn share(self) -> f64 {
        self.piece().map_or(1.0, |p| p.profile().share())
    }

    /// Whether a point of its box in the world, each coordinate 0 to 1, is
    /// inside it at its true size, `ext` in the world: [`Special::inside`]
    /// but for a ramp, whose flat and lip keep their size as it is resized.
    pub fn inside_sized(self, ext: [i32; 3], t: [f64; 3]) -> bool {
        match self.piece() {
            Some(piece) if piece.studded() => crate::studded::inside_sized(piece, self.local_size(ext), local(self.orientation(), t)),
            _ => self.inside(t),
        }
    }

    /// Which of [`looks`] its shape is in the world, and how finely its
    /// curve is drawn for a box of `ext`: the number the editor draws each
    /// brick of the same shape with one mesh by (see [`look_of`]).
    pub fn look(self, ext: [i32; 3]) -> Option<u16> {
        let piece = self.piece()?;
        let look = tables().look[piece.profile() as usize][self.orientation() as usize];
        Some(LOOKS_FROM + look * LEVELS as u16 + detail(piece.profile(), self.local_size(ext)) as u16)
    }
}

/// A point of a box in the world (each coordinate 0 to 1) in the frame of
/// a brick at `orientation`: world `i` is local `perm[i]`, the other way
/// round where it is negated.
fn local(orientation: u8, t: [f64; 3]) -> [f64; 3] {
    let o = ORIENT[orientation as usize % 24];
    let mut u = [0.0; 3];
    for i in 0..3 {
        u[o.perm[i] as usize] = if o.neg >> i & 1 == 1 { 1.0 - t[i] } else { t[i] };
    }
    u
}

/// The look numbers below this are corner masks, which are drawn by mask.
pub const LOOKS_FROM: u16 = 256;

/// How many levels of detail a curve is drawn at: 16, 24 and 32 sides to a
/// whole circle (see [`sides`]).
pub const LEVELS: usize = 3;

/// The level a curve of a piece of local size `size` is drawn at, as the
/// game draws it. A pole of radius (in units, which is its size in cells
/// across) 2 or less has 16 sides, 3 or 4 has 24, and from 5 has 32; the
/// game goes on adding four sides as the radius grows, which on screen is
/// no different from 32 and is not followed. A rounded corner's curve is a
/// quarter of a pole's whose radius is twice its size, and a rounded half's
/// half of one whose radius is the larger of twice its depth and its width.
fn detail(profile: Profile, [x, y, _]: [i32; 3]) -> usize {
    let radius = match profile {
        Profile::Cylinder | Profile::Footed | Profile::Lipped | Profile::Wide => x.max(y),
        Profile::Half => (2 * x).max(y),
        Profile::Corner => 2 * x.max(y),
        // (a round dining plate's curve is drawn finely at every size: it is a stud's at most, a corner of it at every size)
        Profile::DishRound | Profile::DishRoundCorner => return LEVELS - 1,
        _ => return 0,
    };
    if radius <= 2 { 0 } else if radius <= 4 { 1 } else { 2 }
}

/// How many sides a whole circle has at a level of detail.
pub fn sides(level: usize) -> usize {
    [16, 24, 32][level.min(LEVELS - 1)]
}

/// What a look number stands for: a profile, an orientation that turns it
/// to that look, and a level of detail. `None` for a corner mask's number.
pub fn look_of(look: u16) -> Option<(Profile, u8, usize)> {
    let n = look.checked_sub(LOOKS_FROM)? as usize;
    let (shape, level) = (n / LEVELS, n % LEVELS);
    tables().looks.get(shape).map(|&(profile, orientation)| (profile, orientation, level))
}

/// The look number a brick is drawn by: its mask for a corner-mask brick,
/// and for any other its shape's (see [`Special::look`]).
pub fn look(brick: &CellBrick) -> u16 {
    brick.special.look(brick.ext).unwrap_or(brick.mask as u16)
}

/// Each box a brick is drawn as, with its look, as shares of the brick's
/// box in the world: its low corner and its size, each 0 to 1. Every brick
/// is one box, the whole of its own, but a composed plate at a size other
/// than its whole one: its parts (see [`crate::plates::parts`]), each with
/// the look its own turn in the plate and the plate's turn give it, and
/// its box carried from the plate's frame to the world's. A callback, not
/// a list, so that the many bricks of one box each are drawn without
/// making one.
pub fn each_drawn(brick: &CellBrick, f: impl FnMut(u16, [f32; 3], [f32; 3])) {
    drawn(brick, true, f)
}

/// [`each_drawn`], or with `whole` false always the parts (for the test that they are the whole).
fn drawn(brick: &CellBrick, whole: bool, mut f: impl FnMut(u16, [f32; 3], [f32; 3])) {
    let Some(piece) = brick.special.piece().filter(|p| p.composed() || p.studded()) else {
        return f(look(brick), [0.0; 3], [1.0; 3]);
    };
    let o = brick.special.orientation();
    let t = ORIENT[o as usize];
    let size = brick.special.local_size(brick.ext);
    let each = |part: crate::plates::Part| {
        // (the part's own frame laid in the plate's by its turn, then the plate's in the world's)
        let turn = compose(part.turn, o);
        let look = LOOKS_FROM + tables().look[part.profile as usize][turn as usize] * LEVELS as u16 + detail(part.profile, [0; 3]) as u16;
        let (mut lo, mut ext) = ([0.0f32; 3], [0.0f32; 3]);
        for i in 0..3 {
            let a = t.perm[i] as usize;
            let (from, to) = if t.neg >> i & 1 == 1 { (1.0 - part.hi[a], 1.0 - part.lo[a]) } else { (part.lo[a], part.hi[a]) };
            (lo[i], ext[i]) = (from as f32, (to - from) as f32);
        }
        f(look, lo, ext)
    };
    if piece.studded() { crate::studded::parts(piece, size, whole, each) } else { crate::plates::parts(piece, size, whole, each) }
}

/// One more than the largest look number: the size of a table indexed by them.
pub fn look_count() -> usize {
    LOOKS_FROM as usize + tables().looks.len() * LEVELS
}

/// Every look number a brick may be drawn by: the corner masks', then
/// every shape of every piece at each level of detail it is drawn at.
///
/// A shape with no curve is drawn at the first level alone, and the round
/// dining plate's at the last alone (see [`detail`]); their other numbers
/// are left out. The editor makes a mesh for every look in each of its
/// sets (solid, seen through, ghosts), and the studded bricks brought the
/// shapes from 198 to 396: listed at every level that was some 7,000
/// meshes of which a third could never be drawn, and these are fewer than
/// before the studded bricks were added.
pub fn looks() -> Vec<u16> {
    let masks = crate::shapes::all_masks().into_iter().map(u16::from);
    let levels = |profile: Profile| -> Vec<usize> {
        match profile {
            Profile::Cylinder | Profile::Footed | Profile::Lipped | Profile::Wide | Profile::Half | Profile::Corner => (0..LEVELS).collect(),
            Profile::DishRound | Profile::DishRoundCorner => vec![LEVELS - 1],
            _ => vec![0],
        }
    };
    masks.chain(tables().looks.iter().enumerate().flat_map(|(n, (profile, _))| levels(*profile).into_iter().map(move |level| LOOKS_FROM + (n * LEVELS + level) as u16))).collect()
}

/// What is worked out once for every piece in every orientation: the
/// distinct shapes they come to in the world, which shape each is, and
/// which orientation is its mirror image along each axis.
struct Tables {
    /// each distinct shape: its profile, and the first orientation that gives it
    looks: Vec<(Profile, u8)>,
    /// by profile and orientation, which of `looks` (more than 255 of them since the studded bricks)
    look: [[u16; 24]; PROFILES.len()],
    /// by profile, orientation and axis, the orientation of the mirror image
    mirror: [[[u8; 3]; 24]; PROFILES.len()],
}

/// The points a shape is told apart by: the middles of a grid of 9 each
/// way, which every turn and mirror of the box maps onto itself. An odd
/// number keeps them off every boundary these shapes have: off the circle
/// (no two such middles have squares adding to 1) and off the octagon's
/// flats, which are at an irrational distance.
fn samples(inside: impl Fn([f64; 3]) -> bool) -> Vec<bool> {
    const N: usize = 9;
    let at = |v: usize| (v as f64 + 0.5) / N as f64;
    (0..N * N * N).map(|n| inside([at(n % N), at(n / N % N), at(n / (N * N))])).collect()
}

fn tables() -> &'static Tables {
    static TABLES: OnceLock<Tables> = OnceLock::new();
    TABLES.get_or_init(|| {
        let mut looks = Vec::new();
        let mut look = [[0u16; 24]; PROFILES.len()];
        let mut mirror = [[[0u8; 3]; 24]; PROFILES.len()];
        for profile in PROFILES {
            // (a piece with stud marks is told by which end is its top as well as by its shape: a 2x2 round brick upside down is the same cylinder, with its marks the other way;
            // and a studded box part by which side it meets the rest of its brick on, which is drawn without lines: see `studded::marker`)
            let key = |inside: &dyn Fn([f64; 3]) -> [f64; 3]| -> Vec<bool> {
                let mut key = samples(|t| profile.inside(inside(t)));
                if profile.studs().is_some() || profile.stud_faces() {
                    key.extend(samples(|t| inside(t)[2] > 0.5));
                }
                if crate::studded::marker(profile, [0.5; 3]).is_some() {
                    key.extend(samples(|t| crate::studded::marker(profile, inside(t)).unwrap_or(false)));
                }
                key
            };
            let shapes: Vec<Vec<bool>> = (0..24u8).map(|o| key(&|t| local(o, t))).collect();
            for o in 0..24 {
                match (0..o).find(|&first| shapes[first] == shapes[o]) {
                    Some(first) => look[profile as usize][o] = look[profile as usize][first],
                    None => {
                        look[profile as usize][o] = looks.len() as u16;
                        looks.push((profile, o as u8));
                    }
                }
                for axis in 0..3 {
                    let flipped = key(&|mut t: [f64; 3]| {
                        t[axis] = 1.0 - t[axis];
                        local(o as u8, t)
                    });
                    let found = shapes.iter().position(|s| *s == flipped).unwrap_or_else(|| panic!("every piece has a plane of symmetry, so its mirror image is the piece turned: not {profile:?} at {o} along {axis}"));
                    mirror[profile as usize][o][axis] = found as u8;
                }
            }
        }
        Tables { looks, look, mirror }
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::shapes::{quarter, CUBE, UPRIGHT};

    #[test]
    fn a_special_is_two_bytes_and_a_brick_is_still_28() {
        assert_eq!(std::mem::size_of::<CellBrick>(), 28);
        for piece in PIECES {
            for o in 0..24 {
                let s = Special::new(piece, o);
                assert_eq!((s.piece(), s.orientation()), (Some(piece), o));
            }
        }
        assert!(Special::NONE.piece().is_none() && Special::default().is_none());
    }

    /// The fixed bricks are the sizes the game gives them, upright, and no
    /// other; a resizable one takes any size.
    #[test]
    fn each_asset_is_found_at_its_own_size_and_turned() {
        let up = |piece| Special::new(piece, UPRIGHT);
        assert_eq!(up(Piece::RoundWide).asset([10, 10, 2]).unwrap().name, "B_2x2F_Round");
        assert_eq!(up(Piece::Round).asset([5, 5, 6]).unwrap().name, "B_1x1_Round");
        assert!(up(Piece::Round).asset([6, 6, 2]).is_none() && up(Piece::Octo).asset([5, 5, 6]).is_none());
        assert_eq!(up(Piece::Octo).asset([5, 5, 2]).unwrap().name, "B_1x1F_Octo");
        assert_eq!(up(Piece::Pole).asset([3, 3, 40]).unwrap().name, "PB_DefaultPole");
        // a round plate on its side along x is 2 along x and 10 across
        assert_eq!(Special::new(Piece::RoundWide, ALONG[0]).asset([2, 10, 10]).unwrap().name, "B_2x2F_Round");
        assert!(Special::new(Piece::RoundWide, ALONG[0]).asset([10, 10, 2]).is_none());
        // a pole along each axis has its own z along it
        for axis in 0..3 {
            let mut ext = [4, 4, 4];
            ext[axis] = 30;
            assert_eq!(Special::new(Piece::Pole, ALONG[axis]).local_size(ext), [4, 4, 30]);
        }
        for asset in ASSETS {
            assert!(asset.size.is_none_or(|s| brdb_size(asset.name) == Some(s)), "{}", asset.name);
        }
    }

    /// The game's half-extents of the fixed bricks, as `brdb` 1.0.5 lists
    /// them (`assets::brick_sizes`), written out here since the core does
    /// not depend on `brdb`: the editor's test checks its own copy.
    fn brdb_size(name: &str) -> Option<[i32; 3]> {
        Some(match name {
            "B_1x1_Round" => [5, 5, 6],
            "B_1x1F_Round" => [5, 5, 2],
            "B_2x2_Round" => [10, 10, 6],
            "B_2x2F_Round" => [10, 10, 2],
            "B_1x_Octo" | "B_1x_Octo_90Deg" | "B_1x_Octo_T" => [5, 5, 5],
            "B_2x_Octo" | "B_2x_Octo_90Deg" | "B_2x_Octo_T" => [10, 10, 10],
            "B_1x1F_Octo" => [5, 5, 2],
            "B_2x2F_Octo" => [10, 10, 2],
            "B_2x2F_Octo_Converter_Inv" => [10, 10, 2],
            _ => return None,
        })
    }

    /// Turned, a piece's shape turns with it; mirrored, the orientation
    /// found is the mirror image's shape exactly, and twice is where it began.
    #[test]
    fn turning_and_mirroring_move_the_shape_as_a_box_is_moved() {
        for piece in PIECES {
            for o in 0..24u8 {
                let s = Special::new(piece, o);
                for axis in 0..3 {
                    let turn = quarter(axis);
                    // the turn as `transform_mask` reads it: local (of the old world) to the new world
                    let t = ORIENT[turn as usize];
                    let turned = s.turned(turn);
                    let before = samples(|p| s.inside(p));
                    let after = samples(|p| {
                        // the point of the old box that the turn brings here
                        let mut q = [0.0; 3];
                        for i in 0..3 {
                            q[t.perm[i] as usize] = if t.neg >> i & 1 == 1 { 1.0 - p[i] } else { p[i] };
                        }
                        turned.inside(p) == s.inside(q)
                    });
                    assert!(after.iter().all(|same| *same), "{piece:?} at {o} turned about {axis}");
                    let m = s.mirrored(axis);
                    assert_eq!(samples(|mut p| { p[axis] = 1.0 - p[axis]; m.inside(p) }), before, "{piece:?} at {o} mirrored along {axis}");
                    assert_eq!(samples(|p| m.mirrored(axis).inside(p)), before);
                }
            }
        }
    }

    /// The shares given by formula are what a fine grid of the box finds
    /// inside each shape.
    #[test]
    fn each_shape_fills_its_share_of_the_box() {
        const N: usize = 64;
        let at = |v: usize| (v as f64 + 0.5) / N as f64;
        for profile in PROFILES {
            let counted = (0..N * N * N).filter(|n| profile.inside([at(n % N), at(n / N % N), at(n / (N * N))])).count() as f64 / (N * N * N) as f64;
            // (a grid's middles fall on a slant edge's cells unevenly: a few thousandths is that, and a wrong formula is off by tenths;
            // the lattice's edges run along the grid's diagonals, where the middles fall in rows, which is a hundredth or two)
            let near = if matches!(profile, Profile::Lattice | Profile::LatticeRing) { 2e-2 } else { 8e-3 };
            assert!((profile.share() - counted).abs() < near, "{profile:?}: {} by formula, {counted} counted", profile.share());
        }
        let octagon = 2.0 * (OCTAGON - 1.0);
        assert!((Profile::Octagon.share() - octagon).abs() < 1e-12);
        // a T is more than an octagonal rod and less than the box
        assert!(Profile::Tee.share() > octagon && Profile::Tee.share() < 1.0);
        let pole = CellBrick { mask: CUBE, special: Special::new(Piece::Pole, UPRIGHT), min: [0; 3], ext: [2, 2, 15] };
        assert!((pole.volume() - std::f64::consts::FRAC_PI_4 * 60.0).abs() < 1e-9);
    }

    /// The distance has the sign of the shape at every point tried, and
    /// changes by no more than a point moves: with the sign, that is what
    /// makes it no more than the true distance.
    #[test]
    fn the_distance_has_the_shapes_sign_and_is_never_too_far() {
        let mut n = crate::pattern::Numbers(7);
        for piece in PIECES {
            for o in [UPRIGHT, 3, 8, 13, 22] {
                let s = Special::new(piece, o);
                let (min, ext) = ([2, -3, 1], [[5, 5, 6], [10, 4, 7], [3, 9, 2]][o as usize % 3]);
                let at = |n: &mut crate::pattern::Numbers| [0, 1, 2].map(|k| min[k] as f64 + (n.unit() * 1.4 - 0.2) * ext[k] as f64);
                for _ in 0..400 {
                    let (p, q) = (at(&mut n), at(&mut n));
                    let t = [0, 1, 2].map(|k| (p[k] - min[k] as f64) / ext[k] as f64);
                    // (a ramp at the true size of its box, whose flat and lip keep their size)
                    let inside = t.iter().all(|v| (0.0..=1.0).contains(v)) && s.inside_sized(ext, t);
                    let d = s.distance(min, ext, p);
                    // (a point within a hair of the surface may fall either way)
                    assert!(d.abs() < 1e-9 || (d < 0.0) == inside, "{piece:?} at {o}: {d} at {p:?}");
                    let apart = (0..3).map(|k| (p[k] - q[k]).powi(2)).sum::<f64>().sqrt();
                    assert!((d - s.distance(min, ext, q)).abs() <= apart + 1e-9, "{piece:?} at {o}");
                }
            }
        }
    }

    /// Looks: one for every distinct shape in the world, a round brick's
    /// and a round plate's not a pole's (the brick stands on a narrower
    /// foot, the plate has a lip), and a pole's detail grows with its size
    /// as the game's does.
    #[test]
    fn looks_tell_shapes_apart_and_share_them_where_alike() {
        let n = |profile: Profile| tables().looks.iter().filter(|l| l.0 == profile).count();
        // a cylinder or an octagonal rod lies along one of three axes; the
        // half and the corner have their curve one of four ways about one
        // of three; the elbow's two arms and the T's branch are on twelve
        // pairs of faces; the converter has six faces to stand its octagon
        // on, and the round brick and plate six ways to stand
        // (the 2x2 round brick, a cylinder, six too: its ends carry different stud marks)
        // (and the composed plates: a whole dish six ways to stand, as the
        // round brick, the lattice and its ring three, alike both ways up;
        // a quarter of a dish or an edge all 24, and the floor's slab six)
        // (and the studded bricks: the brick six ways to stand, its studs on one end; every ramp
        // and part of one all 24, a box part told by the side it meets the rest on; a slope's
        // wedge 12, the same turned end over end about the line across its slope)
        assert_eq!(PROFILES.map(n), [3, 3, 12, 12, 6, 12, 12, 6, 6, 6, 6, 6, 3, 24, 24, 24, 24, 6, 3, 6, 24, 24, 24, 24, 24, 24, 12, 24]);
        // the 2x2 round brick and plate are not drawn as a pole of their size, which has no marks
        assert_ne!(Special::new(Piece::RoundWide, UPRIGHT).look([10, 10, 6]), Special::new(Piece::Pole, UPRIGHT).look([10, 10, 6]));
        assert_ne!(Special::new(Piece::RoundWide, UPRIGHT).look([10, 10, 2]), Special::new(Piece::Pole, UPRIGHT).look([10, 10, 2]));
        assert_ne!(Special::new(Piece::Pole, UPRIGHT).look([5, 5, 6]), Special::new(Piece::Round, UPRIGHT).look([5, 5, 6]));
        assert_ne!(Special::new(Piece::RoundPlate, UPRIGHT).look([5, 5, 2]), Special::new(Piece::Round, UPRIGHT).look([5, 5, 2]));
        assert_ne!(Special::new(Piece::Pole, UPRIGHT).look([5, 5, 6]), Special::new(Piece::Pole, ALONG[0]).look([6, 5, 5]));
        let level = |ext| look_of(Special::new(Piece::Pole, UPRIGHT).look(ext).unwrap()).unwrap().2;
        assert_eq!([level([2, 2, 9]), level([4, 4, 9]), level([5, 5, 9]), level([40, 40, 2])], [0, 1, 2, 2]);
        // (the 78 looks there were before the composed plates keep their numbers, and the plates' theirs: the studded bricks' are after)
        assert!(tables().looks[..78].iter().all(|(profile, _)| !profile.composed() && !profile.studded()) && tables().looks[78..198].iter().all(|(profile, _)| profile.composed()) && tables().looks[198..].iter().all(|(profile, _)| profile.studded()));
        // every look a brick is drawn by is listed, once, and none other than a curve's at more than one level
        let listed = looks();
        assert_eq!(listed.iter().collect::<std::collections::BTreeSet<_>>().len(), listed.len());
        for piece in PIECES {
            for o in 0..24 {
                for ext in [[1, 1, 1], [2, 2, 9], [4, 4, 9], [10, 10, 2], [15, 20, 6], [40, 40, 40]] {
                    let brick = CellBrick { mask: CUBE, special: Special::new(piece, o), min: [0; 3], ext };
                    each_drawn(&brick, |look, _, _| assert!(listed.contains(&look), "{piece:?} at {o}, {ext:?}: look {look}"));
                }
            }
        }
        assert!(listed.len() < crate::shapes::all_masks().len() + (78 + 120) * LEVELS, "fewer meshes than before the studded bricks");
        assert_eq!(look(&CellBrick { mask: CUBE, special: Special::NONE, min: [0; 3], ext: [1; 3] }), CUBE as u16);
    }

    /// A composed plate drawn in parts is the shape it should be, however
    /// it is turned: at 2x2 studs the parts make its whole dish or lattice
    /// point for point, and at 3x3 and 2x4 a round plate is a rounded
    /// square and a rounded rectangle with a stud's corners, a square plate
    /// keeps its rim and wall a stud's width in from its sides, and a
    /// lattice has a ring to a stud.
    #[test]
    fn a_composed_plate_in_parts_is_its_shape_turned() {
        use crate::plates::{inside as plate, FLOOR, ROUND, SQUARE};
        // (whether a point is in a section, by the parts' own test: a corner part with the middle at d = 0)
        let in_section = |section: &[[f64; 2]], d: f64, z: f64| plate(if section == ROUND.as_slice() { Profile::DishRoundEdge } else { Profile::DishSquareEdge }, [d.min(1.5), 0.5, z]);
        // what each piece is at `size` cells in its own frame, at a point given in cells of it
        let truth = |piece: Piece, size: [i32; 3], p: [f64; 3]| -> bool {
            let z = p[2] / size[2] as f64;
            // (how far in from the sides a dish's corners' middles are: a stud, or half a short side)
            let inset = [0, 1].map(|k| (size[k] as f64 / 2.0).min(5.0));
            let near = [0, 1].map(|k| p[k].clamp(inset[k], size[k] as f64 - inset[k]));
            let (dx, dy) = ((p[0] - near[0]) / inset[0], (p[1] - near[1]) / inset[1]);
            match piece {
                Piece::DishRound => in_section(&ROUND, dx.hypot(dy), z),
                Piece::DishSquare => in_section(&SQUARE, dx.abs().max(dy.abs()), z) || (dx == 0.0 && dy == 0.0 && z <= FLOOR),
                _ => crate::plates::in_ring((p[0] / 5.0).fract(), (p[1] / 5.0).fract()),
            }
        };
        const N: usize = 11;
        let at = |v: usize| (v as f64 + 0.5) / N as f64;
        for piece in [Piece::DishRound, Piece::DishSquare, Piece::Lattice] {
            let tall = if piece == Piece::Lattice { 1 } else { 2 };
            for size in [[10, 10, tall], [15, 15, tall], [10, 20, tall], [5, 15, tall]] {
                for o in [UPRIGHT, 17, 3, 8, 13, 22] {
                    let s = Special::new(piece, o);
                    // (the box in the world that is `size` in its own frame)
                    let perm = ORIENT[o as usize].perm;
                    let ext = [0, 1, 2].map(|i| size[perm[i] as usize]);
                    let brick = CellBrick { mask: CUBE, special: s, min: [0; 3], ext };
                    let mut parts: Vec<(u16, [f32; 3], [f32; 3])> = Vec::new();
                    drawn(&brick, false, |look, lo, size| parts.push((look, lo, size)));
                    for n in 0..N * N * N {
                        let t = [at(n % N), at(n / N % N), at(n / (N * N))];
                        let part = parts.iter().find(|(_, lo, size)| (0..3).all(|k| t[k] >= lo[k] as f64 && t[k] <= (lo[k] + size[k]) as f64)).expect("every point is in a part");
                        let (profile, turn, _) = look_of(part.0).unwrap();
                        let within = [0, 1, 2].map(|k| (t[k] - part.1[k] as f64) / part.2[k] as f64);
                        let drawn = profile.inside(local(turn, within));
                        let own = local(o, t);
                        let expected = truth(piece, size, [0, 1, 2].map(|k| own[k] * size[k] as f64));
                        assert_eq!(drawn, expected, "{piece:?} at {size:?} turned {o}, at {t:?}");
                        if size[0] == 10 && size[1] == 10 {
                            assert_eq!(drawn, s.inside(t), "{piece:?} whole, turned {o}, at {t:?}");
                        }
                    }
                }
            }
        }
    }
}
