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
