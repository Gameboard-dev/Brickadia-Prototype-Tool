//! Plants in pots: the Plant form's Potted category.
//!
//! A potted plant, a hanging basket, a window box and a trellis with its
//! climber were pieces of furniture until 2026-11-18, when the user moved
//! them to the Plant form (docs/plan/plants.md Part 4). Their containers
//! are still laid out by the furniture's code (`furniture::pots` and
//! `furniture::trellis`): a pot is boards and boxes laid by rule, as a
//! table is, and the plant in it is already a plant grown by this module
//! and fitted. What moved is where they are chosen and how their settings
//! are kept: by name here, where they were packed into the furniture's
//! `count`, `choice`, `second`, `books` and `extra`.
//!
//! A potted kind takes the Plant form's meaning of its size: its point is
//! the middle of the floor of its box, `rise` its height, `radius` half its
//! depth, and `stretch.x` its width over its depth, as a hedge with one
//! point takes `stretch.x` for its length.

use super::Kind;
use crate::furniture::{Furniture, Kind as Piece, CLIMBERS, PLANTS};

pub use crate::furniture::BARE;

/// The settings of a plant in a pot, by name.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Pot {
    /// 0 the seed picks; 1 terracotta, 2 glazed, 3 square planter, 4 tall planter
    pub shape: i32,
    /// 0 the seed picks; [`BARE`] for none, an empty pot; otherwise a place
    /// in `furniture::PLANTS`, from 1
    pub plant: i32,
    /// the pot's height in tenths of the whole, 0 for the usual
    pub height: i32,
    /// a trellis: 0 the seed picks; 1 square, 2 diamond, 3 arched
    pub lattice: i32,
    /// a trellis: microbricks between slats, 0 for as its width has it
    pub slats: i32,
    /// a trellis: 0 the seed picks; otherwise a place in `furniture::CLIMBERS`, from 1
    pub climber: i32,
    /// a trellis: how much of it the climber covers, 0 to 100
    pub cover: i32,
}

impl Default for Pot {
    fn default() -> Pot {
        // (a trellis's climber a few years old, with lattice still to climb, as it started as furniture)
        Pot { shape: 0, plant: 0, height: 0, lattice: 0, slats: 0, climber: 0, cover: 60 }
    }
}

/// The most tenths of the whole a pot may be asked to stand, and the most
/// microbricks between a trellis's slats.
pub const MOST_POT_HEIGHT: i32 = 8;
pub const MOST_SLATS: i32 = 8;

impl Pot {
    /// The same settings, each within what it may be.
    pub fn clamped(self) -> Pot {
        Pot { shape: self.shape.clamp(0, 4), plant: self.plant.clamp(BARE, PLANTS.len() as i32), height: self.height.clamp(0, MOST_POT_HEIGHT), lattice: self.lattice.clamp(0, 3), slats: self.slats.clamp(0, MOST_SLATS), climber: self.climber.clamp(0, CLIMBERS.len() as i32), cover: self.cover.clamp(0, 100) }
    }

    /// What a plant of `kind` in this pot is built with from `seed`: each
    /// setting left to the seed (0, which the panel lists as Random) as
    /// the seed picks it, and the rest as they are. A diamond lattice is
    /// laid in sloped bricks, and is square with them off (`wedges`), as
    /// `furniture::trellis` builds it.
    ///
    /// The panel shows the pick beside Random, so a list says what was
    /// built and not only that the seed chose (the user's rule: a control
    /// shows what was built).
    pub fn picked(self, kind: Kind, seed: u64, wedges: bool) -> Pot {
        use crate::furniture::{seed_climber, seed_lattice, seed_plant, seed_pot, Set};
        let (p, more) = (self.clamped(), Set::of(seed).more);
        let piece = match kind {
            Kind::Basket => Piece::Basket,
            Kind::WindowBox => Piece::WindowBox,
            _ => Piece::Potted,
        };
        let plant = || PLANTS.iter().position(|p| p.0 == seed_plant(piece, more)).map_or(1, |n| n as i32 + 1);
        let lattice = if p.lattice == 0 { seed_lattice(more) } else { p.lattice };
        Pot {
            shape: if p.shape == 0 && kind == Kind::Potted { seed_pot(more) } else { p.shape },
            plant: if p.plant == 0 && kind != Kind::Trellis { plant() } else { p.plant },
            lattice: if kind == Kind::Trellis && lattice == 2 && !wedges { 1 } else if kind == Kind::Trellis { lattice } else { p.lattice },
            climber: if p.climber == 0 && kind == Kind::Trellis { seed_climber(more) } else { p.climber },
            ..p
        }
    }

    /// A trellis's own settings as the Another button gives them for its
    /// new `seed`: the lattice the seed picks, and from 2 to 5 microbricks
    /// between slats (an opening of 3 to 6 cells, the range a trellis's
    /// width gives when it is left to it). The climber and its coverage
    /// are kept: the seed already gives another climber, and the user
    /// asked for another trellis, which a climber left alone shows best.
    ///
    /// Another took only the next seed until 2026-11-19, which reshuffled
    /// the climber's stems and kept the lattice, so the trellis itself
    /// never changed (the user: "it doesn't change the trellis itself").
    /// From the seed, as every other pick is, so one seed is one trellis
    /// whether it was reached by Another or typed.
    pub fn another_trellis(self, seed: u64) -> Pot {
        let more = crate::furniture::Set::of(seed).more;
        let slats = 2 + ((crate::pattern::Numbers(seed ^ 0x7E11_15A7_5E7C_4A3D).unit() * 4.0) as i32).min(3);
        Pot { lattice: crate::furniture::seed_lattice(more), slats, ..self }
    }

    /// The piece of furniture code that lays out a plant of `kind` in this
    /// pot, of seed `seed`, its leaves walked through if `walked`. `None`
    /// for a kind that is not in a pot.
    pub fn furniture(&self, kind: Kind, seed: u64, walked: bool) -> Option<Furniture> {
        let p = self.clamped();
        let (piece, count, choice, second, books) = match kind {
            Kind::Potted => (Piece::Potted, p.height, p.shape, p.plant, 0),
            Kind::Basket => (Piece::Basket, 0, 0, p.plant, 0),
            Kind::WindowBox => (Piece::WindowBox, p.height, 0, p.plant, 0),
            Kind::Trellis => (Piece::Trellis, p.slats, p.lattice, p.climber, p.cover),
            _ => return None,
        };
        Some(Furniture { seed, count, choice, second, books, extra: walked, ..Furniture::of(piece) })
    }
}

/// The width, depth and height a kind in a pot starts at, in cells: what it
/// started at as furniture. `None` for a kind that is not in a pot.
pub fn usual_box(kind: Kind) -> Option<[f64; 3]> {
    let piece = match kind {
        Kind::Potted => Piece::Potted,
        Kind::Basket => Piece::Basket,
        Kind::WindowBox => Piece::WindowBox,
        Kind::Trellis => Piece::Trellis,
        _ => return None,
    };
    Some(Furniture::usual_size(piece))
}

/// The least width, depth and height, in cells, a kind in a pot is built
/// as itself in. Under them the furniture's code lays something plainer:
/// a potted plant a block, a hanging basket a potted plant, a window box
/// a potted plant (and so too one less than twice as wide as deep), and a
/// trellis its planter with no lattice. `None` for a kind not in a pot.
/// The Size slider holds a pot at these, and the panel says what is built
/// under them, so neither changes the kind without a word.
pub fn least_box(kind: Kind) -> Option<[f64; 3]> {
    match kind {
        Kind::Potted => Some([5.0, 5.0, 6.0]),
        Kind::Basket => Some([7.0, 5.0, 10.0]),
        Kind::WindowBox => Some([8.0, 4.0, 6.0]),
        Kind::Trellis => Some([7.0, 6.0, 10.0]),
        _ => None,
    }
}

/// What a kind in a pot of these whole sides is built as in place of
/// itself, said as the panel says it; `None` where it is built as itself
/// (see [`least_box`]).
pub fn too_small(kind: Kind, [w, d, h]: [f64; 3]) -> Option<&'static str> {
    let [lw, ld, lh] = least_box(kind)?;
    let small = w < lw || d < ld || h < lh || (kind == Kind::WindowBox && w < 2.0 * d);
    small.then_some(match kind {
        Kind::Potted => "At under 5 wide, 5 deep and 6 tall, a potted plant is built as a block.",
        Kind::Basket => "At under 7 wide, 5 deep and 10 tall, a hanging basket is built as a potted plant.",
        Kind::WindowBox => "At under 4 deep or 6 tall, or less than twice as wide as deep, a window box is built as a potted plant.",
        _ => "At under 7 wide, 6 deep and 10 tall, a trellis is built as its planter, with no lattice.",
    })
}
