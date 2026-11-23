//! What a piece's seed decides, and the settings each kind shows.
//!
//! The seed picks every choice a kind does not set itself: the legs, how
//! heavy the sections are, whether fronts are panelled, what a handle is.
//! It picks them the same way for every kind ([`Set::of`] is given no
//! kind), so a dining table and a chair of one seed have the same legs,
//! the same weight and the same wood, and are plainly a set.
//!
//! There were once named styles (modern, farmhouse and the rest), each a
//! list of what went together, and the seed chose within one. They were
//! taken out at the user's request: the panel shows each kind's own
//! choices and nothing else. One rule of theirs is kept because without it
//! the pieces look wrong: a metal frame is thin and plain (see `Set::of`).

use super::{Furniture, Kind, MOST_COUNT};
use crate::pattern::Numbers;

/// What a table or a chair stands on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Leg {
    Square,
    /// narrowing to the floor on its two inner faces, by sloped pieces
    Tapered,
    /// a square leg with a neck, a ball and a foot, as a lathe leaves one
    Turned,
    /// two end frames and a rail between them, in place of four legs
    Trestle,
    /// one column on a base
    Pedestal,
    /// a round leg: the game's pole, as thick as a square leg would be (the bricks phase, 2026-11-18)
    Round,
}

/// What fills a chair's back between its posts.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Back {
    Slats,
    Ladder,
    Panel,
    Spindles,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Handle {
    Knob,
    Bar,
    None,
}

/// What a cupboard stands on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stand {
    Plinth,
    Feet,
}

/// The shape of a lamp's shade.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Shade {
    Drum,
    Cone,
    Globe,
}

/// What one seed comes to: the choices every piece of a set shares. A
/// kind's own settings may overrule one of them (see [`Set::for_piece`]).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Set {
    pub leg: Leg,
    /// how heavy its sections are: -1 thin, 0, or 1 heavy
    pub heavy: i32,
    /// the colour number of legs and frames: wood, or metal
    pub frame: u8,
    /// how far a top stands out past what carries it, in cells
    pub overhang: i32,
    /// whether a top is laid in planks of two tones
    pub planks: bool,
    pub apron: bool,
    pub stretcher: bool,
    /// whether a small table's top is round
    pub round: bool,
    pub back: Back,
    pub cushion: bool,
    /// whether doors and drawer fronts have a raised frame round a panel
    pub panelled: bool,
    pub handle: Handle,
    pub stand: Stand,
    pub moulding: bool,
    pub shade: Shade,
    /// whether a sofa's arms are rolled (sloped outwards at the top)
    pub rolled: bool,
    /// whether a lamp's stem rises from a pottery jar
    pub jar: bool,
    /// whether a chandelier's arms end in bulbs rather than candles
    pub bulbs: bool,
    /// a number from 0 up to, not including, 1, for whatever else a piece has to choose
    pub more: f64,
}

/// One of `from`, as `u` (from 0 to 1) picks. A choice listed twice is
/// picked twice as often.
fn one<T: Copy>(from: &[T], u: f64) -> T {
    from[((u * from.len() as f64) as usize).min(from.len() - 1)]
}

impl Set {
    /// The choices `seed` picks. The numbers are drawn in one order, one
    /// to each choice, so adding a choice at the end moves no other.
    pub fn of(seed: u64) -> Set {
        let mut numbers = Numbers(seed ^ 0xF0A1_17E5_5E7C_4A3D);
        let mut u = || numbers.unit();
        let (leg, back, handle, stand, shade, round, cushion, stretcher, more) = (u(), u(), u(), u(), u(), u(), u(), u(), u());
        let (metal, heavy, overhang, planks, apron, panelled, moulding, rolled, jar, bulbs) = (u(), u(), u(), u(), u(), u(), u(), u(), u(), u());
        use super::{METAL, WOOD};
        // A metal frame is thin and plain: square legs, light sections, no
        // planks or mouldings, its top flush, and bulbs where there are
        // lights. Drawn freely, a seed gave turned metal legs under a
        // planked top with a cornice, which no maker builds. Every other
        // choice is free of every other. (The weights are near what the
        // old styles gave over many seeds: turned and square legs most,
        // a trestle least.)
        let metal = metal < 0.2;
        Set {
            leg: if metal { Leg::Square } else { one(&[Leg::Square, Leg::Square, Leg::Tapered, Leg::Tapered, Leg::Turned, Leg::Turned, Leg::Turned, Leg::Trestle], leg) },
            heavy: if metal { -1 } else { one(&[-1, 0, 0, 1], heavy) },
            frame: if metal { METAL } else { WOOD },
            overhang: (!metal && overhang < 0.7) as i32,
            planks: !metal && planks < 0.35,
            apron: !metal && apron < 0.7,
            stretcher: metal || stretcher < 0.35,
            round: round < 0.4,
            back: one(&[Back::Slats, Back::Ladder, Back::Panel, Back::Spindles], back),
            cushion: cushion < 0.5,
            panelled: !metal && panelled < 0.5,
            handle: one(&[Handle::Knob, Handle::Knob, Handle::Bar, Handle::Bar, Handle::None], handle),
            stand: one(&[Stand::Plinth, Stand::Feet], stand),
            moulding: !metal && moulding < 0.3,
            shade: one(&[Shade::Drum, Shade::Cone, Shade::Globe], shade),
            rolled: rolled < 0.3,
            jar: !metal && jar < 0.5,
            bulbs: metal || bulbs < 0.3,
            more,
        }
    }

    /// The set as one piece has it: what the piece's own settings say in
    /// place of the seed's choice, wherever they say anything (0 leaves
    /// the seed's). Which setting means what is each kind's own affair
    /// (see [`settings`]).
    pub fn for_piece(f: &Furniture) -> Set {
        let mut set = Set::of(f.seed);
        let pick = |at: i32| (at - 1).max(0) as usize;
        match f.kind {
            Kind::Dining | Kind::Coffee | Kind::Side | Kind::Desk => {
                if f.choice > 0 {
                    set.leg = [Leg::Square, Leg::Tapered, Leg::Turned, Leg::Trestle, Leg::Pedestal, Leg::Round][pick(f.choice).min(5)];
                }
                // (a coffee table's legs are poles unless another leg is asked for: the user, when it came back, 2026-11-18)
                if f.kind == Kind::Coffee && f.choice == 0 {
                    set.leg = Leg::Round;
                }
                if f.second > 0 {
                    set.round = f.second == 2;
                }
            }
            Kind::Chair | Kind::Bench | Kind::BarStool => {
                // (a bar stool's choice is its base, which `seating::bar_stool` reads)
                if f.choice > 0 && f.kind != Kind::BarStool {
                    set.back = [Back::Slats, Back::Ladder, Back::Panel, Back::Spindles][pick(f.choice).min(3)];
                }
                if f.second > 0 {
                    set.cushion = f.second == 2;
                }
            }
            Kind::Sofa => {
                if f.choice > 0 {
                    set.rolled = f.choice == 2;
                }
                if f.second > 0 {
                    set.stand = [Stand::Feet, Stand::Plinth][pick(f.second).min(1)];
                }
            }
            Kind::Cupboard | Kind::Drawers => {
                if f.choice > 0 {
                    set.handle = [Handle::Knob, Handle::Bar, Handle::None][pick(f.choice).min(2)];
                }
                if f.second > 0 {
                    set.stand = [Stand::Plinth, Stand::Feet][pick(f.second).min(1)];
                }
            }
            Kind::Lamp | Kind::Sconce => {
                if f.choice > 0 {
                    set.shade = [Shade::Drum, Shade::Cone, Shade::Globe][pick(f.choice).min(2)];
                }
            }
            Kind::Bed => {
                // (the design asked for or the seed's: see `bed::chosen`; a classic bed's headboard is the first three)
                let design = super::bed::chosen(f);
                if (1..=3).contains(&design) {
                    set.back = [Back::Panel, Back::Slats, Back::Ladder][pick(design)];
                }
            }
            // (a plant in a pot reads its settings itself: see `pots` and `trellis`)
            // (a chandelier, four-poster, Tiffany lamp and staircase read their own: see `picked`)
            Kind::Bookcase | Kind::Chandelier | Kind::FourPoster | Kind::Tiffany | Kind::Staircase | Kind::Potted | Kind::Basket | Kind::WindowBox | Kind::Trellis | Kind::Painting | Kind::Portrait => {}
        }
        set
    }
}

/// Which of `n` choices a setting asks for, from 0: what `value` says
/// (1 for the first, as the panel numbers them), or for 0 what the seed
/// picks. `salt` keeps one kind's pick from following another's, so that
/// a seed's chandelier design does not decide its bed's.
pub(super) fn picked(value: i32, n: usize, seed: u64, salt: u64) -> usize {
    if value > 0 {
        return ((value - 1) as usize).min(n - 1);
    }
    one(&(0..n).collect::<Vec<usize>>(), Numbers(seed ^ salt).unit())
}

/// Which of a piece's settings a control changes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Field {
    Count,
    Choice,
    Second,
    Extra,
    Shine,
    /// a width of its parts, in cells (`Furniture::span`): never 0, so a slider from `LEAST_SPAN` to the setting's `most`
    Span,
    /// a tick for bevelled edges (`Furniture::bevel`)
    Bevel,
}

/// One setting of a kind, as the panel shows it: which field it is, what
/// it is called for this kind, and either the names of its choices (the
/// first being 0, the seed's pick) or, for a number, the most it may be
/// (0 being "as its size has it").
#[derive(Clone, Copy, Debug)]
pub struct Setting {
    pub field: Field,
    pub label: &'static str,
    pub choices: &'static [&'static str],
    pub most: i32,
}

const fn choice(field: Field, label: &'static str, choices: &'static [&'static str]) -> Setting {
    Setting { field, label, choices, most: choices.len() as i32 - 1 }
}

const fn number(label: &'static str, most: i32) -> Setting {
    Setting { field: Field::Count, label, choices: &[], most }
}

const fn tick(field: Field, label: &'static str) -> Setting {
    Setting { field, label, choices: &[], most: 1 }
}

const BY_SEED: &str = "Random";
const LEGS: Setting = choice(Field::Choice, "Legs", &[BY_SEED, "Square", "Tapered", "Turned", "Trestle", "Pedestal", "Round"]);
const TOP: Setting = choice(Field::Second, "Top", &[BY_SEED, "Rectangular", "Round"]);
const BACKS: Setting = choice(Field::Choice, "Back", &[BY_SEED, "Slats", "Ladder", "Panel", "Spindles"]);
const SEAT: Setting = choice(Field::Second, "Seat", &[BY_SEED, "Bare", "Cushion"]);
const ARMS: Setting = choice(Field::Choice, "Arms", &[BY_SEED, "Square", "Rolled"]);
const UNDER: Setting = choice(Field::Second, "Stands on", &[BY_SEED, "Legs", "A skirt to the floor"]);
const HANDLES: Setting = choice(Field::Choice, "Handles", &[BY_SEED, "Knobs", "Bars", "None"]);
const STANDS: Setting = choice(Field::Second, "Stands on", &[BY_SEED, "A plinth", "Feet"]);
const SHADES: Setting = choice(Field::Choice, "Shade", &[BY_SEED, "Drum", "Cone", "Globe"]);
const SHINE: Setting = tick(Field::Shine, "Lights shine in the game");

/// The settings a kind has beyond its size and its seed, in the order the
/// panel shows them. A bookcase's are its own (see the panel).
pub fn settings(kind: Kind) -> &'static [Setting] {
    match kind {
        Kind::Bookcase => const { &[] },
        Kind::Dining => const { &[LEGS, TOP, tick(Field::Extra, "Stretchers between the legs")] },
        Kind::Coffee => const { &[LEGS, tick(Field::Extra, "A shelf underneath")] },
        Kind::Side => const { &[LEGS, TOP, tick(Field::Extra, "A drawer")] },
        Kind::Desk => const { &[choice(Field::Choice, "Legs", &[BY_SEED, "Square", "Tapered", "Turned"]), number("Drawers", 6), tick(Field::Extra, "Drawers at both ends")] },
        Kind::Chair => const { &[BACKS, SEAT, tick(Field::Extra, "Arms")] },
        // (the cushions' width and bevel after the seat, which says whether there are cushions at all: the user, 2026-11-19)
        Kind::Bench => const { &[tick(Field::Extra, "A back"), BACKS, SEAT, Setting { field: Field::Span, label: "Cushion width", choices: &[], most: super::MOST_SPAN }, tick(Field::Bevel, "Bevelled cushions")] },
        Kind::BarStool => const { &[choice(Field::Choice, "Base", &[BY_SEED, "Pedestal", "Legs"]), SEAT, tick(Field::Extra, "A back")] },
        Kind::Sofa => const { &[number("Seats", 6), ARMS, UNDER] },
        Kind::Cupboard => const { &[number("Doors", 6), HANDLES, STANDS, tick(Field::Extra, "A drawer under the doors")] },
        Kind::Drawers => const { &[number("Drawers", 8), HANDLES, STANDS, tick(Field::Extra, "Two small drawers at the top")] },
        Kind::Lamp | Kind::Sconce => const { &[SHADES, SHINE] },
        // (the plain brass chandelier was removed by the user on 2026-11-18: the smallest of these four is today's small chandelier)
        Kind::Chandelier => const { &[choice(Field::Choice, "Design", &[BY_SEED, "Georgian", "Maria Theresa", "Basket", "Gasolier"]), number("Arms", MOST_COUNT), SHINE] },
        Kind::FourPoster => const { &[choice(Field::Choice, "Design", &[BY_SEED, "Elizabethan", "Full tester", "Half tester", "Canopy", "Modern"]), choice(Field::Second, "Posts", &[BY_SEED, "Turned", "Reeded", "Plain"]), tick(Field::Extra, "Curtains")] },
        Kind::Tiffany => const { &[choice(Field::Choice, "Shade", &[BY_SEED, "Cone", "Dome", "Irregular"]), choice(Field::Second, "Glass", &[BY_SEED, "Geometric", "Dragonfly", "Wisteria"]), SHINE] },
        Kind::Staircase => const { &[choice(Field::Choice, "Shape", &[BY_SEED, "Straight", "Dog-leg", "L-shaped", "Spiral"]), number("Riser", 6), tick(Field::Extra, "Balusters and a hand rail")] },
        // (plants in pots are the Plant form's, with settings of their own: see `tree::Pot`)
        Kind::Potted | Kind::Basket | Kind::WindowBox | Kind::Trellis => const { &[] },
        Kind::Painting => const { &[choice(Field::Choice, "Subject", &["The seed picks", "A sunset", "A landscape", "An abstract"]), tick(Field::Extra, "A mount inside the frame")] },
        Kind::Portrait => const { &[choice(Field::Choice, "Wears", &["The seed picks", "Nothing", "Glasses", "A hat", "A beard"]), tick(Field::Extra, "A mount inside the frame")] },
        Kind::Bed => const { &[choice(Field::Choice, "Design", &[BY_SEED, "Panel", "Slats", "Rails", "Platform", "Upholstered", "Sleigh", "Metal frame"]), choice(Field::Second, "Pillows", &["As its width has it", "One", "Two"]), tick(Field::Extra, "A footboard")] },
    }
}
