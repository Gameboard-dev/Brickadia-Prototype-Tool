//! The Maze's settings, each written once (see [`crate::settings`] for
//! what the table becomes, and docs/plan/extending.md for how to add one).

use super::*;
use crate::settings::settings;

/// [`Maze::entrance`] held: any number of degrees, as the turn it is.
fn entrance_kept(m: &Maze) -> i32 {
    m.entrance.rem_euclid(360)
}

settings! {
    /// How a maze is made: the settings a form carries for it. Its size is the
    /// form's `radius` (to the middle of its outside wall), its walls are the
    /// form's `thick` through and its `rise` tall.
    #[derive(Clone, Copy, Debug, PartialEq)]
    pub struct Maze, table MazeTable, new is "for a maze the editor starts" {
        /// which maze: rings about a round room, or squares about a square one
        kind: word(Kind, KINDS) = Kind::Theta => {
            label: "Kind",
            help: "Theta is rings round a round room. Grid is square cells round a square room.",
            mcp: "`theta` (rings of corridors about a round room, the walls arcs and spokes) or `grid` (square cells about a square room)",
        }
        /// How many rings, the room in the middle counted as the first. The
        /// corridors are the radius divided by this wide, wall and all.
        rings: whole(RINGS.0, RINGS.1) = 6 => {
            label: "Rings",
            help: "How many rings, 2 to 40, counting the room. Changing it keeps the corridors' width and resizes the maze.",
            mcp: "how many rings, the room in the middle counted as the first; a grid has that many cells from its middle to its edge",
        }
        /// theta: how many cells the first ring round the room is divided into
        divisions: whole(1, MOST_DIVISIONS) = 4 => {
            label: "Cells in the first ring", log: true,
            help: "How many cells spokes cut the first ring into, 1 to 64. Fewer are used where there is no room to pass.",
            mcp: "how many cells the first ring of a theta maze is cut into",
        }
        /// Theta: how the number of cells grows outwards. 0 doubles it
        /// wherever the cells would otherwise be wider than they are deep;
        /// any other number doubles it every that many rings.
        grow: whole(0, MOST_GROW) = 0 => {
            label: "Cells double",
            help: "How the cells of a ring multiply outwards: doubled where cells would grow too wide, or every 1 to 8 rings.",
            mcp: "how the number of cells grows outwards in a theta maze, 0 doubling it wherever the cells would otherwise be over twice as wide as a corridor, and any other number doubling it every that many rings (2 is what the old brickmaze generator did)",
        }
        /// which maze: any number, each a different one
        seed: seed = 1 => {
            help: "Which maze. Each whole number is a different one.",
            mcp: "any whole number, each a different maze",
        }
        /// where on the rim the way in is, in degrees round from the x axis
        entrance: whole(0, 359) = 270, clamp entrance_kept => {
            label: "Way in, round the rim", unit: "°",
            help: "Where the way in is on the rim, in degrees round from the X axis.",
            mcp: "where on the rim the way in is, in degrees round from the x axis",
        }
        /// how many cells thick the floor under it is; 0 for none
        floor: whole(0, MOST_FLOOR) = 0 => {
            label: "Floor thickness (0 for none)",
            help: "A floor under the whole maze, 0 to 8 microbricks thick. 0 is no floor.",
            mcp: "how thick a floor under the whole maze is, 0 for none",
        }
        /// whether the way through is marked, as a strip along the ground
        solution: flag = false => {
            label: "Mark the way through",
            help: "A strip along the ground from the way in to the room, in its own colour. Untick it before copying a maze to be solved.",
            mcp: "1 lays a strip a microbrick high along the ground from the way in to the room",
        }
        /// whether the walls are hedge (see [`crate::tree`]) and not built;
        /// chosen in the panel as the walls' texture
        hedge: flag = false => {
            mcp: "1 makes the walls hedge, grown as a `tree` form's hedge is, whose `tree` settings give its fullness, bend and extras (berries)",
        }
        /// Whether a footpath of separate stepping stones runs along the
        /// corridors between the hedges, a cell thick at their foot and kept
        /// off it (see [`walls::Walls`]). A
        /// hedge maze's alone: the user asked for it there (2026-11-18), and a
        /// built wall's colours have no room for the stones' (see
        /// [`walls::PATH`]).
        path: flag = false => {
            label: "Stepping-stone footpath",
            help: "Stepping stones along the corridors, apart from each other and from the hedges. With the way through marked, the stones keep their colours and the strip runs on the ground between them.",
            mcp: "hedge only: 1 fills the corridors between the hedges with stepping stones, one flat layer a microbrick thick at the hedges' foot (on the floor if there is one) and under no hedge; with `solution` 1 the stones keep their colours and the strip is laid on the ground in the gaps between them",
        }
    }
}
