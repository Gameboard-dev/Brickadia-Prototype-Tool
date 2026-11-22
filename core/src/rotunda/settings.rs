//! A round form's shape settings, each written once (see
//! [`crate::settings`] for what the table becomes, and
//! docs/plan/extending.md for how to add one).

use super::*;
use crate::settings::settings;

settings! {
    /// How a sphere is drawn out, and a round greenhouse's roof, kept in
    /// `Spec::rotunda`. A sphere reads `elongate` and a circle `roof`;
    /// other forms take no notice of either.
    #[derive(Clone, Copy, PartialEq, Debug)]
    pub struct Rotunda, table RotundaTable, new is "for a sphere or a circle the editor starts" {
        /// How a sphere stretched past round is drawn out (see [`Plan::of`]).
        elongate: word(Elongate, ELONGATES) = Elongate::Stretch => {
            label: "Elongate",
            help: "How a sphere stretched longer than round is drawn out. Stretch scales it into an ellipsoid. Vault keeps it round and puts a straight part in its middle: taller, upright walls under a dome (a rotunda); longer, a vault with domed ends. With Glass these are greenhouses.",
            mcp: "`stretch` (the usual: stretched longer than round, a sphere is scaled into an ellipsoid) or `vault` (kept round with a straight part in the middle: taller, upright walls under a dome, a rotunda; longer one way, a barrel vault with domed ends), for a sphere",
        }
        /// A round greenhouse's roof (see [`round_house`]).
        roof: word(Roof, ROOFS) = Roof::Dome => {
            label: "Roof",
            help: "A filled circle with Glass lying flat (facing Z) and deeper than 3 is a round greenhouse, upright glass walls the Depth tall round the circle. Its roof: a dome or a cone as tall as the radius, or flat.",
            mcp: "a round greenhouse's roof, `dome`, `cone` (each as tall as the radius over the walls) or `flat`: a filled circle with glass lying flat (plane 2) and deeper than 3 is a greenhouse with upright glass walls its depth tall",
        }
    }
}
