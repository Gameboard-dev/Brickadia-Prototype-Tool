//! What a stained form's colours follow, so that a change of colour alone
//! recolours its bricks without fitting them again.
//!
//! Every coloured piece of stained glass takes its colour by a rule from
//! a key its place fixes: a random piece by [`Glass::piece_colour`] of its
//! key, a round window's ring by [`Glass::ring_colour`], a stripe by
//! [`stained::stripe_colour`] of its number, a part of a picture by the
//! colour [`palette::colour_groups`] gives its group. The rule and the key
//! are the piece's [`Hue`]. Period and Colours (the settings
//! [`Glass::uncoloured`] leaves out) change the colour a hue comes out as,
//! and neither the hue nor a cell of the piece. So a build keeps each
//! brick's hue ([`Tints`], `Built::tints`), and the editor colours the
//! bricks it has from them (`Built::recoloured`) where it built them again:
//! a large window took a second or more to fit for a change of Period
//! (the user, 2026-11-23: "When the edit is a colour change only it should
//! not require refitting the bricks or rerunning the algorithm, only
//! recolouring the existing bricks").
//!
//! A build keeps them only where its bricks are the same whatever the
//! colours: where no two cells of different hues that might come out one
//! colour touch ([`Tinting::of`] in `Laid::finish`), since cells of one
//! colour side by side are joined into one brick, and where the join of
//! alike bricks after (`fit_volume::join_alike`) joined none of two hues
//! ([`Tinting::tints`]). The Cathedral fails the first: the glass under its
//! lead's own layer is laid part to part with no lead between, so a
//! period that gives two parts beside each other one colour joins them, a
//! few percent fewer bricks, and it is built again for a change of colour.
//! So does a picture that says nothing of its hues (`Picture::hue` empty),
//! which is any picture but those drawn here.

use super::palette::{self, Group};
use super::{stained, Glass};
use crate::shapes::CellBrick;
use std::collections::HashMap;

/// What a piece of glass takes its colour from (see the module's notes).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Hue {
    /// The colour it was built in, whatever the colour settings: lead,
    /// frame, stone, a plain pane, and glass no setting recolours (a
    /// Grisaille subject's, in grisaille's colours whatever the period, or
    /// the Rose subject's own).
    Fixed,
    /// A random piece: [`Glass::piece_colour`] of its key.
    Piece(u64),
    /// A piece of a round window's rings: [`Glass::ring_colour`] of its key.
    Ring(u64),
    /// A stripe: [`stained::stripe_colour`] of its number `k`, with the
    /// seed it was drawn with (each face of a box its own).
    Stripe { seed: u64, k: i64 },
    /// A part of a picture drawn with `seed`: the colour
    /// [`palette::colour_groups`] gives its group `g`.
    Group { seed: u64, g: u32 },
    /// A colour no rule here says how to follow: a build with any is
    /// built again for a change of colour.
    Unknown,
}

impl Hue {
    /// The colour `glass` gives it, `groups` being each picture's colours
    /// by its seed; `None` for a hue that keeps the colour it was built in.
    pub(super) fn colour(self, glass: &Glass, groups: &[(u64, Vec<u8>)]) -> Option<u8> {
        match self {
            Hue::Fixed | Hue::Unknown => None,
            Hue::Piece(key) => Some(glass.piece_colour(key)),
            Hue::Ring(key) => Some(glass.ring_colour(key)),
            Hue::Stripe { seed, k } => Some(stained::stripe_colour(seed, k, glass.colours)),
            Hue::Group { seed, g } => groups.iter().find(|(s, _)| *s == seed).and_then(|(_, colours)| colours.get(g as usize).copied()),
        }
    }
}

/// The hues of a build's cells, numbered: 0 is [`Hue::Fixed`], so that
/// the cells of plain glass and of the frame need none.
#[derive(Default)]
pub(super) struct Hues {
    hues: Vec<Hue>,
    numbers: HashMap<Hue, u32>,
    /// each picture's groups, by the seed it was drawn with
    groups: Vec<(u64, Vec<Group>)>,
    /// whether any cell has a [`Hue::Unknown`]
    unknown: bool,
}

impl Hues {
    /// `hue`'s number, given it if it has none yet.
    pub(super) fn number(&mut self, hue: Hue) -> u32 {
        match hue {
            Hue::Fixed => 0,
            Hue::Unknown => {
                self.unknown = true;
                0
            }
            _ => {
                if self.hues.is_empty() {
                    self.hues.push(Hue::Fixed);
                }
                let next = self.hues.len() as u32;
                *self.numbers.entry(hue).or_insert_with(|| {
                    self.hues.push(hue);
                    next
                })
            }
        }
    }

    /// Keep the groups of a picture drawn with `seed`, for its
    /// [`Hue::Group`]s.
    pub(super) fn groups(&mut self, seed: u64, groups: &[Group]) {
        if !self.groups.iter().any(|(s, _)| *s == seed) {
            self.groups.push((seed, groups.to_vec()));
        }
    }
}

/// The hue of each cell of a glazed form's box ([`Hues`]'s numbers, x
/// fastest; empty where every cell is [`Hue::Fixed`]), kept from its
/// laying (`Laid`) until its bricks are joined, to find each brick's.
pub(crate) struct Tinting {
    min: [i32; 3],
    n: [usize; 3],
    hue: Vec<u32>,
    hues: Hues,
}

impl Tinting {
    /// The hues of `n` cells from `min`, `hue` each, given `part` each
    /// and laid as `shape` (0 for none): `None` where some cell has an
    /// [`Hue::Unknown`], or two cells side by side might be joined for a
    /// colour and not for another (see the module's notes). Two cells of
    /// one hue are always one colour; a cell of the frame (part 0, never a
    /// colour of glass) is never one with glass; and two of fixed hues
    /// keep the colours they have.
    pub(super) fn of(min: [i32; 3], n: [usize; 3], hue: Vec<u32>, hues: Hues, shape: &[u8], part: &[u8]) -> Option<Tinting> {
        if hues.unknown {
            return None;
        }
        if !hue.is_empty() {
            let strides = [1, n[0], n[0] * n[1]];
            let apart = |a: usize, b: usize| hue[a] == hue[b] || (hue[a] == 0 && hue[b] == 0) || (hue[a] == 0 && part[a] == super::FRAME) || (hue[b] == 0 && part[b] == super::FRAME);
            for i in (0..shape.len()).filter(|&i| shape[i] != 0) {
                let at = [i % n[0], i / n[0] % n[1], i / strides[2]];
                for k in 0..3 {
                    let j = i + strides[k];
                    if at[k] + 1 < n[k] && shape[j] != 0 && !apart(i, j) {
                        return None;
                    }
                }
            }
        }
        Some(Tinting { min, n, hue, hues })
    }

    /// Each brick's hue's number: its middle cell's, as `Laid::finish`
    /// colours a stretched ramp by its middle cell, the bricks having been
    /// flipped by `flips` since they were laid (see `spec::mirrors`). A
    /// brick off the box (an arch's legs) is of a fixed hue.
    pub(crate) fn numbers(&self, bricks: &[CellBrick], flips: &[Option<f64>; 3]) -> Vec<u32> {
        if self.hue.is_empty() {
            return vec![0; bricks.len()];
        }
        bricks
            .iter()
            .map(|b| {
                let mut at = [0usize; 3];
                for k in 0..3 {
                    // (the brick as it was laid: `spec::build_at`'s flip undone)
                    let low = flips[k].map_or(b.min[k], |twice| twice as i32 - b.min[k] - b.ext[k]);
                    let v = low + b.ext[k] / 2 - self.min[k];
                    if v < 0 || v as usize >= self.n[k] {
                        return 0;
                    }
                    at[k] = v as usize;
                }
                self.hue[at[0] + self.n[0] * (at[1] + self.n[1] * at[2])]
            })
            .collect()
    }

    /// How much of each hue `bricks` are, `numbers` being theirs: the
    /// volume of their solid, in cells.
    pub(crate) fn tally(&self, bricks: &[CellBrick], numbers: &[u32]) -> Vec<f64> {
        let mut volume = vec![0.0; self.hues.hues.len().max(1)];
        for (b, &n) in bricks.iter().zip(numbers) {
            volume[n as usize] += b.volume();
        }
        volume
    }

    /// The hues of the bricks of `numbers`, built in `glass` as `shades`:
    /// `None` unless `joined` (the tally of each hue after the join of
    /// alike bricks) is `before`'s, which shows the join joined no bricks
    /// of two hues, and the hues give every brick the colour it was built
    /// in.
    pub(crate) fn tints(self, numbers: Vec<u32>, before: &[f64], joined: &[f64], glass: &Glass, shades: &[u8]) -> Option<Tints> {
        // (a volume is a sum of a few kinds of share of whole cells, so far apart that rounding alone is well inside this)
        let same = before.len() == joined.len() && before.iter().zip(joined).all(|(a, b)| (a - b).abs() < 1e-3);
        let tints = Tints { hues: self.hues.hues, groups: self.hues.groups, of: numbers };
        (same && tints.shades(glass, shades) == shades).then_some(tints)
    }
}

/// Each brick's hue, kept with its build (`Built::tints`) to recolour it
/// by ([`Tints::shades`]).
#[derive(Clone, Debug, Default)]
pub struct Tints {
    /// the hues there are, by number; 0, where there is any, is [`Hue::Fixed`]
    hues: Vec<Hue>,
    /// each picture's groups, by the seed it was drawn with
    groups: Vec<(u64, Vec<Group>)>,
    /// each brick's hue's number, in the order of the bricks
    of: Vec<u32>,
}

impl Tints {
    /// The colour number of each brick as `glass` colours it, `shades`
    /// being those it was built in, which a fixed hue keeps. Each hue's
    /// colour is found once, and each picture's groups coloured once.
    pub fn shades(&self, glass: &Glass, shades: &[u8]) -> Vec<u8> {
        let groups: Vec<(u64, Vec<u8>)> = self.groups.iter().map(|(seed, groups)| (*seed, palette::colour_groups(groups, glass.period, *seed))).collect();
        let colour: Vec<Option<u8>> = self.hues.iter().map(|hue| hue.colour(glass, &groups)).collect();
        self.of.iter().zip(shades).map(|(&n, &was)| colour.get(n as usize).copied().flatten().unwrap_or(was)).collect()
    }
}
