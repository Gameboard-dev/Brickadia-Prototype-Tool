//! The Pillar's settings, each written once (see [`crate::settings`] for
//! what the table becomes, and docs/plan/extending.md for how to add one).

use super::*;
use crate::settings::settings;

/// [`Pillar::shafts`] held: a clustered pier has four shafts or eight.
fn shafts_kept(p: &Pillar) -> i32 {
    if p.shafts >= 8 { 8 } else { 4 }
}

settings! {
    /// A pillar's settings, kept in `Spec::pillar`. Its diameter is twice the
    /// form's `radius` and its height the form's `rise` (`None` for the
    /// order's own, see [`natural_height`]).
    #[derive(Clone, Copy, PartialEq, Debug)]
    pub struct Pillar, table PillarTable, new is "for a pillar the editor starts" {
        /// which pillar (see [`Order`])
        order: word(Order, ORDERS) = Order::Tuscan => {
            label: "Order",
            help: "Which kind of pillar: a plain pier, a classical order, a clustered or a cushion column. An order the pillar is too thin for is greyed.",
            mcp: "`pier` (a plain post), `tuscan`, `doric` (Greek, no base), `ionic`, `corinthian`, `clustered` (Gothic shafts round a core) or `cushion` (Romanesque)",
        }
        /// A square section: the order's pilaster. Pier, Tuscan, Doric, Ionic
        /// and Corinthian only, since every order has its pilaster; the others
        /// take no notice of it.
        square: flag = false => {
            label: "Square (a pilaster)",
            help: "A square shaft with flat faces, the order's pilaster, in place of a round one.",
            mcp: "1 makes the shaft square, the order's pilaster (pier, tuscan, doric, ionic and corinthian only)",
        }
        /// Flutes on a Doric, Ionic or Corinthian shaft (from 16 across; see [`flutes`]).
        fluted: flag = true => {
            label: "Fluted",
            help: "Upright grooves round the shaft, from 16 across. 20 on a Doric shaft and 24 on others from 32.",
            mcp: "1 cuts flutes in a doric, ionic or corinthian shaft, from 16 across",
        }
        /// A base under a Doric column, which then has the Roman proportion of
        /// 8 diameters: Roman Doric as a setting, not an order (architecture.md §1.1).
        base: flag = false => {
            label: "Base (Roman Doric)",
            help: "Stands the Doric column on a base, the Roman Doric, and makes it 8 diameters tall.",
            mcp: "1 stands a doric column on a base, 8 diameters tall",
        }
        /// Corinthian: Ionic scrolls over its leaves, the Composite capital
        /// (the user, 2026-11-18).
        composite: flag = false => {
            label: "Composite (Ionic scrolls over the leaves)",
            help: "Ionic scrolls on the corners over the leaves: the Composite capital.",
            mcp: "1 gives a corinthian capital Ionic scrolls over its leaves",
        }
        /// A pedestal a third of the column's height.
        pedestal: flag = false => {
            label: "Pedestal",
            help: "A pedestal under the column, a third of its height.",
            mcp: "1 stands it on a pedestal a third of the column's height",
        }
        /// An entablature a quarter of the column's height: architrave, frieze
        /// and cornice, running across the tops of a colonnade.
        entablature: flag = false => {
            label: "Entablature",
            help: "A beam over the column a quarter of its height: architrave, frieze and cornice. Over a row it runs across them all.",
            mcp: "1 lays architrave, frieze and cornice a quarter of its height over it, one beam across a whole row",
        }
        /// Clustered: shafts round the core, 4 or 8 (8 from 24 across).
        shafts: whole(4, 8) = 4, clamp shafts_kept => {
            label: "Shafts",
            help: "How many slender shafts stand round the core. Eight need 24 across.",
            mcp: "a clustered pier's shafts round its core, 4 or 8 (8 from 24 across)",
        }
        /// How many pillars stand in a row along x: a colonnade.
        count: whole(1, MOST_COUNT) = 1 => {
            label: "Pillars in a row",
            help: "How many pillars stand in a row along X: a colonnade.",
            mcp: "how many pillars stand in a row along x, the row's middle at the point",
        }
        /// The clear space between two pillars of a colonnade, in lower
        /// diameters: the classical intercolumniation, so that a row keeps its
        /// look as the pillars are made larger. 2.25 is Vitruvius's eustyle,
        /// the spacing he thought best (III.3.6).
        spacing: number(SPACING.0, SPACING.1) = 2.25 => {
            label: "Spacing (diameters)", step: 0.25,
            help: "The clear space between two pillars of the row, in diameters. 2.25 is the classical spacing.",
            mcp: "the clear space between two of them, in diameters (2.25 is Vitruvius's)",
        }
    }
}
