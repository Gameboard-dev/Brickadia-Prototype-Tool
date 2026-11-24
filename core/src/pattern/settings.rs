//! The Mosaic's settings, each written once (see [`crate::settings`] for
//! what the table becomes, and docs/plan/extending.md for how to add one).

use super::*;
use crate::settings::settings;

/// The save words of the styles, with their places in [`STYLES`]: a list
/// the save and the panel read as any other word setting's, made from
/// `STYLES` when compiled so that a style is named in one place.
pub const STYLE_WORDS: [(usize, &str); STYLES.len()] = {
    let mut words = [(0, ""); STYLES.len()];
    let mut k = 0;
    while k < STYLES.len() {
        words[k] = (k, STYLES[k].name);
        k += 1;
    }
    words
};

/// The name of a mosaic's style, or "" for one that is none of them.
fn style_name(m: &Mosaic) -> &'static str {
    STYLES.get(m.style).map_or("", |s| s.name)
}

/// [`Mosaic::sunk`] held: only cobblestone and bricks have mortar sunk.
fn sunk_kept(m: &Mosaic) -> bool {
    m.sunk && matches!(style_name(m), "bricks" | "cobblestone")
}

/// [`Mosaic::bevel`] held: only bricks are bevelled and planks grooved,
/// and a brick whose mortar is sunk is not bevelled, since both cut its
/// top cell.
fn bevel_kept(m: &Mosaic) -> bool {
    let name = style_name(m);
    m.bevel && (name == "planks" || (name == "bricks" && !sunk_kept(m)))
}

settings! {
    /// How a mosaic is laid: the settings a form carries for it. Not given,
    /// a setting is as MCP documents it: mortar, the half-brick bond, level
    /// courses, cobbles all alike, bricks of one length.
    #[derive(Clone, Copy, Debug, PartialEq)]
    pub struct Mosaic, table MosaicTable, new is "for a mosaic the editor starts" {
        /// which of [`STYLES`]
        style: word(usize, STYLE_WORDS) = 0 => {
            label: "Style",
            help: "Which pattern of tiles is laid.",
            mcp: "`medallions` (ringed figures repeated over the floor), `rug` (a Persian carpet: nested borders, a lobed medallion with pendants, corner pieces, scrolling stems with flowers; it wants a rectangle 100 or more across to show its detail), both mirror-symmetric and set out from the middle of the floor; `planks` (a floor of boards); `bricks` (courses of bricks, every one a rectangle); or `cobblestone` (stones of any shape fitted together)",
        }
        /// how large the boards, bricks or cobbles of a style that has them
        /// are: 2 is the usual, 1 half that, 4 twice it (medallions and the
        /// rug take no notice of it)
        size: whole(1, 8) = 2 => {
            label: "Size",
            help: "How large the boards, bricks or cobbles are, 1 to 8. 2 is the usual size.",
            mcp: "how large the boards, bricks or cobbles are (2 is usual)",
        }
        /// Whether the pattern has a bevel or a groove, cut one cell into the
        /// form's top face: for bricks, the top cell of each slopes down to its
        /// edge all round it (see [`Masonry`]); for planks, a groove between
        /// one row of boards and the next (see [`lay_tiles`]). Medallions, a
        /// rug and cobblestone have none.
        bevel: flag = false, clamp bevel_kept => {
            label: "Grooved",
            help: "Each row of boards stands a microbrick proud of the next. Needs a form 2 or more deep.",
            mcp: "1 to slope the outer microbrick of every brick down to its edge on every flat face of the form (a box's six, a slab's top and bottom where it is 3 or more deep), or to groove planks of size 3 or more (each row of boards one microbrick proud of the next), in a form 2 or more deep, and 0 for flat, which it is for every other style",
        }
        /// how many tiles wide the plain border round the edge is
        border: whole(0, 6) = 0 => {
            label: "Border",
            help: "Microbricks of plain ground round the pattern's edge, 0 to 6.",
            mcp: "how many microbricks of plain border",
        }
        /// which filling: any number, each a different mosaic. The editor's
        /// starts at 1, as every seed it starts does.
        seed: seed = 0, new 1 => {
            label: "Seed",
            help: "Which one of the pattern. Each whole number is a different one, and Another also moves to the next set of colours.",
            mcp: "any whole number, each a different pattern",
        }
        /// whether bricks or cobbles have a tile of mortar between them
        mortar: flag = true => {
            label: "Mortar between",
            help: "A microbrick of mortar between the pieces. Without it, give the pattern several colours to tell them apart.",
            mcp: "for bricks and cobblestone, 1 for a microbrick of mortar between pieces and 0 for none",
        }
        /// how far each course of bricks is moved along from the one before,
        /// as so many hundredths of a brick's length: 0 stacks the bricks in
        /// columns, 50 is the half-brick step of a running bond. For bricks
        /// all of one length, in level courses: with either stagger below
        /// ticked, the joints are placed by that. Not in the panel, which
        /// has the two staggers alone (the user, 2026-11-24: "There should
        /// only be two tickboxes"); a save or MCP may set it.
        stagger: whole(0, 100) = 50 => {
            label: "Stagger", unit: "%",
            help: "How far each course is moved along from the one before, 0 to 50% of a brick. 50% is the usual half-brick bond. For bricks of one length, with neither Horizontal Stagger nor Vertical Stagger ticked.",
            mcp: "for bricks of one length (both staggers below set to 0), how far each course is moved along from the one before, in hundredths of a brick (50 is the usual bond, 0 stacks them)",
        }
        /// whether the courses of bricks run up the floor and not across it,
        /// so that the stagger is from side to side
        upright: flag = false => {
            label: "Courses upright",
            help: "Runs the courses up the floor, so the bricks stand on end.",
            mcp: "for bricks, 1 for courses running up the floor and 0 for across",
        }
        /// How unlike one another the cobbles are, 0 to 100, each way: along
        /// the rows and across them. At 0 they are all alike that way.
        /// (Bricks had it too, and the user found a slider of how uneven
        /// bricks are made no sense, 2026-11-24: bricks have the two
        /// staggers below instead.)
        uneven: pair(0, 100) = [0, 0] => {
            label: "Uneven", unit: "%",
            help: "How unlike one another the cobbles are along the rows and across them, 0 to 100% each.",
            mcp: "for cobblestone, how unlike one another the cobbles are along the rows and across them; give it about 60 and 60, since cobbles all alike are a grid of squares",
        }
        /// Whether the mortar between bricks or cobbles lies a cell below
        /// them, so that they stand proud of it with flat tops and upright
        /// sides (see [`lay_tiles`]). It needs mortar. On bricks it takes the
        /// place of a bevel: a brick is bevelled or its mortar sunk, not both,
        /// since both cut the same top cell.
        sunk: flag = false, clamp sunk_kept => {
            label: "Mortar sunk",
            help: "The mortar lies a microbrick below the stones. Needs a form 2 or more deep.",
            mcp: "1 to lay the mortar of cobblestone or bricks one microbrick below them (on bricks in place of a bevel), in a form 2 or more deep, and 0 for flat",
        }
        /// Whether bricks are of many lengths, each joint of a course placed
        /// so that it never lines up with one of the course above or below:
        /// no brick's top or bottom edge starts and ends where the brick
        /// over or under it does (the user, 2026-11-24). See [`Masonry`].
        horizontal_stagger: flag = true => {
            label: "Horizontal Stagger",
            help: "Bricks of many lengths, laid so that no upright joint lines up with one in the course above or below.",
            mcp: "for bricks, 1 for bricks of many lengths whose upright joints never line up from one course to the next, and 0 for bricks of one length laid by `stagger`",
        }
        /// Whether bricks are of several heights, laid so that no brick's
        /// left or right side starts and ends where the side of the brick
        /// beside it does: the lines between courses are broken. With
        /// Horizontal Stagger as well, both hold (see [`Masonry`]).
        vertical_stagger: flag = false => {
            label: "Vertical Stagger",
            help: "Bricks of several heights, laid so that no brick's sides start and end where those of the brick beside it do: the lines between courses are broken.",
            mcp: "for bricks, 1 for bricks of several heights whose sides never start and end where those of the brick beside them do, so that no line between courses runs on, and 0 for level courses",
        }
    }
}
