//! How a landscape's ground is dressed: blades of grass, as every lawn has
//! been, or studded plates on the game's stud grid (the user, 2026-11-20:
//! "plate-based styles, using plates for the terrain rather than
//! microbricks (plants remain microbricks)"). The plates themselves are
//! laid out in [`super::plated`]; this is the choice and what it changes
//! about the blades.

use super::*;

/// How a landscape's ground is dressed.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Style {
    /// Blades of grass in tufts over a skin of soil, as every lawn has
    /// been: the default, and what a lawn saved before there was a choice
    /// opens as.
    #[default]
    Blades,
    /// Studded plates on the stud grid, whole plates tall, with the game's
    /// ramps between their levels (see [`super::plated`]); no blades.
    Plates,
    /// Plates, with blades on the grass of the shore (the blocks of grass
    /// with sand, a bank or water in them) and of the cells laid one by
    /// one. Not offered in the panel yet.
    PlatesFringe,
    /// Plates, with a tuft of blades here and there over them. Not offered
    /// in the panel yet.
    PlatesTufts,
}

/// Every style and the word a file and the MCP give it, in the order the
/// file's word list is read in. The two hybrids are read and written like
/// the others, so that a picture or a test can ask for them, but the
/// panel offers only [`OFFERED`] until the user has judged them.
pub const STYLES: [(Style, &str); 4] = [(Style::Blades, "blades"), (Style::Plates, "plates"), (Style::PlatesFringe, "plates-fringe"), (Style::PlatesTufts, "plates-tufts")];

/// The styles the Landscape panel offers.
pub const OFFERED: [Style; 2] = [Style::Blades, Style::Plates];

impl Style {
    /// Whether its ground is studded plates (every style but Blades).
    pub fn plated(self) -> bool {
        self != Style::Blades
    }

    /// Whether it grows blades anywhere: Blades, and the hybrids.
    pub fn bladed(self) -> bool {
        matches!(self, Style::Blades | Style::PlatesFringe | Style::PlatesTufts)
    }

    /// The name the panel shows.
    pub fn title(self) -> &'static str {
        match self {
            Style::Blades => "Blades",
            Style::Plates => "Studded plates",
            Style::PlatesFringe => "Plates, blades by the water",
            Style::PlatesTufts => "Plates, tufts of blades",
        }
    }

    /// Its word in a file and the MCP.
    pub fn word(self) -> &'static str {
        STYLES.iter().find(|s| s.0 == self).map_or("blades", |s| s.1)
    }
}

impl std::str::FromStr for Style {
    type Err = String;
    fn from_str(word: &str) -> Result<Style, String> {
        STYLES.iter().find(|s| s.1 == word).map(|s| s.0).ok_or_else(|| format!("no style {word}: {}", STYLES.map(|s| s.1).join(", ")))
    }
}

impl Rule<'_> {
    /// Whether a tuft of blades stands at `tuft` in this style.
    ///
    /// Blades and the fringe: every tuft, as Blades lays them, since in
    /// the fringe the plates' cells but the shore's already take no blades
    /// (see `tile`).
    /// The tufts: one in eight, few enough that the bricks are mostly the
    /// plates' and many enough that the ground reads as grass from a
    /// player's height, each the usual tuft so that a player close by
    /// sees the blades as before. (One in eight came to 0.28 of Blades'
    /// bricks over microbrick plates in the styles prototype of
    /// 2026-11-19.)
    pub(super) fn tufted(&self, tuft: &Tuft) -> bool {
        match self.style {
            Style::PlatesTufts => hash(tuft.a, tuft.b, 97, self.seed) < 0.125,
            Style::Plates => false,
            _ => true,
        }
    }
}
