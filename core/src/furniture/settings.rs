//! The Furniture's settings, each written once (see [`crate::settings`] for
//! what the table becomes, and docs/plan/extending.md for how to add one).
//!
//! A kind starts with values of its own (`of`: a side table has its
//! drawer), and a plant in a pot may have no second choice (see
//! `pots::BARE`). The settings of the kind's own (count, choice, second,
//! extra, shine, span and bevel) have no label here: each kind names them
//! itself, in [`super::settings`], and their help is a line to a kind
//! (`kind: what it does`), as the panel's `for_name` reads it.

use super::*;
use crate::settings::settings;

settings! {
    /// The settings a form carries for its furniture. Its size is the form's
    /// own, kept as a cube's is.
    #[derive(Clone, Copy, Debug, PartialEq)]
    pub struct Furniture, table FurnitureTable, by Kind in KINDS {
        kind: word(Kind, KINDS) = Kind::Bookcase, of |k| k => {
            mcp: "which piece, one of `bookcase`; `cupboard` (low and long, a sideboard), `drawers` (a chest of them); `dining`, `coffee` (low, its top a pane of glass in a wooden frame), `side` (tables), `desk`; `chair`, `bench`, `barstool` (a round seat on a pole or four round legs), `sofa` (with one seat, an armchair); `lamp` (a table lamp, or tall a standard lamp), `chandelier` (Georgian, Maria Theresa, Basket or Gasolier; under 10 across, a single shade on a rod), `sconce`, `tiffany` (a shade of coloured glass on a bronze base); `bed`, `fourposter`; `painting`, `portrait` (framed, to hang on a wall); `staircase` (straight, dog-leg, L-shaped or spiral)",
        }
        /// which arrangement of books: any number, each a different one
        seed: seed = 1 => {
            help: "bookcase: Which arrangement of books. Each whole number is a different one.\ncupboard, drawers, dining, coffee, side, desk, chair, bench, barstool, sofa, lamp, chandelier, sconce, bed, painting, portrait, fourposter, tiffany, staircase: Which piece. It picks every setting left on Random, and pieces of one seed match.",
            mcp: "any whole number; it picks every choice left at 0, and the colours. Pieces with the same seed are a set, with the same legs, weight and woods: to furnish a room give every piece the same seed",
        }
        /// how thick its boards are, in cells
        board: whole(1, MOST_BOARD) = 2 => {
            label: "Board thickness",
            help: "How thick the boards are, 1 to 8 microbricks. A small bookcase gets thinner boards.",
            mcp: "how thick a bookcase's boards are",
        }
        /// How many shelves it has between its bottom and its top, in each
        /// bay; 0 for as many as the height has room for at `spacing`.
        shelves: whole(0, MOST_SHELVES) = 0 => {
            label: "Shelves",
            help: "How many shelves stand between the bottom and the top. At the far left, as many as Shelf spacing allows.",
            mcp: "how many shelves a bookcase has between bottom and top, or 0 for as many as fit at `spacing`",
        }
        /// the clear height wanted between one shelf and the next, in cells
        spacing: whole(LEAST_SPACING, MOST_SPACING) = 11 => {
            label: "Shelf spacing", log: true,
            help: "The clear height wanted between one shelf and the next, in microbricks.",
            mcp: "the clear height between a bookcase's shelves",
        }
        /// The widest a bay may be before an upright is put in to divide it,
        /// in cells; 0 for no uprights however wide it is.
        bay: whole(LEAST_BAY, MOST_BAY) = 34, clamp |f| if f.bay <= 0 { 0 } else { f.bay.clamp(LEAST_BAY, MOST_BAY) } => {
            label: "Widest bay", log: true,
            help: "The widest an opening may be, in microbricks. A wider bookcase is divided into equal bays.",
            mcp: "the widest a bookcase's opening may be before an upright divides it, or 0 for no uprights",
        }
        /// how far the bottom board is lifted off the floor, on a plinth; 0 for standing on it
        plinth: whole(0, MOST_PLINTH) = 3 => {
            label: "Plinth height",
            help: "How far the bottom shelf is lifted off the floor, 0 to 20 microbricks.",
            mcp: "how far a bookcase's bottom shelf is lifted off the floor, on a plinth",
        }
        /// whether it has a back panel
        back: flag = true => {
            label: "Back panel",
            help: "A thin panel closing the back, in the second wood colour.",
            mcp: "a bookcase's back panel",
        }
        /// whether it has a cornice under its top and a skirting round its foot
        moulding: flag = true => {
            label: "Cornice and skirting",
            help: "A chamfered cornice under the top and a skirting round the foot. The size stays the size of the whole.",
            mcp: "a bookcase's cornice and skirting",
        }
        /// How full of books it is, from 0 (bare shelves) to 100 (every
        /// shelf packed). A trellis's is how much of it its climber covers,
        /// and starts at a plant a few years old, with lattice still to climb.
        books: whole(0, 100) = 85, of |k| if k == Kind::Trellis { 60 } else { 85 } => {
            label: "Books", unit: "%",
            help: "How full the shelves are, from bare to packed.",
            mcp: "how full a bookcase's shelves are",
        }
        /// A number of the kind's own, 0 for as many as its size has room
        /// for: a cupboard's doors, a chest's drawers, a sofa's seats.
        count: whole(0, MOST_COUNT) = 0 => {
            help: "desk: Drawers in each pedestal. By its size, one for every 6 microbricks of height.\nsofa: Seats, each with a back cushion. By its size, one for each stretch as wide as the seat is deep.\ncupboard: Doors side by side. By its size, one for every 14 microbricks of width.\ndrawers: Drawers, the deepest at the bottom. By its size, one for every 6 microbricks of height.\nchandelier: Arms in the lowest tier, or candles on a basket's hoop. By its size, 4 to 24.\nstaircase: The height of each step in microbricks. At the far left, 2.",
            mcp: "0 for as many as the size has room for: a cupboard's doors, a chest's or desk's drawers, a sofa's seats, a chandelier's arms in its lowest tier; a staircase's riser in microbricks (0 for 2)",
        }
        /// A choice of the kind's own, 0 for whatever the seed picks: a
        /// table's legs, a chair's back, a cupboard's handles, a lamp's shade.
        /// A staircase starts straight, the shape it is most often, and not
        /// as its seed picks.
        choice: whole(0, MOST_COUNT) = 0, of |k| (k == Kind::Staircase) as i32 => {
            help: "dining, coffee, side: Square, tapered, turned or round legs, a trestle at each end, or one pedestal. A leg too thin for its kind is square. A coffee table's legs are round unless set.\nbarstool: One pedestal with a foot ring, or four round legs with rails.\ndesk: The legs at the end without drawers: square, tapered or turned.\nchair, bench: What fills the back: upright slats, ladder rails, a solid panel or spindles.\nsofa: Square arms, or rolled ones.\ncupboard, drawers: Knobs, bars or no handles. Handles are metal in the game.\nlamp, sconce: The shade: a straight drum, a cone or a globe.\nbed: A classic bed whose headboard is a panel, upright slats or rails across; or a modern one: Platform, a low wide base with the mattress set in and a plain board behind; Upholstered, a padded base and a tall padded headboard in channels; Sleigh, a head and a lower foot curving out as they rise; Metal frame, thin posts, rails and spindles in metal. The seed picks among the classic three.\npainting: What it shows: a sunset over water, hills with firs, or an abstract. Each has its own colours.\nportrait: What the sitter wears. The seed picks the sitter.\nchandelier: Georgian, with a glass stem and arms in tiers; Maria Theresa, a frame of beaded bands; Basket, candles on a hoop hung with strings of beads; or Gasolier, with brass arms and glass tulips.\nfourposter: Elizabethan, with a wooden tester and panelled headboard; Full tester, with a valance on four posts; Half tester, a canopy over the head; Canopy, with arched rails and swags; or Modern, thin square posts and a plain frame of rails with no valance. The seed picks among the first four.\ntiffany: The shade: a cone, a dome, or a dome with a lobed lower edge.\nstaircase: Straight, a dog-leg with a half landing, an L with a quarter landing, or a spiral round a post.",
            mcp: "0 for the seed's: table legs (1 square, 2 tapered, 3 turned, 4 trestle, 5 pedestal, 6 round; a coffee table's are round when 0), a bar stool's base (1 pedestal, 2 legs), a chair's or bench's back (1 slats, 2 ladder, 3 panel, 4 spindles), a sofa's arms (1 square, 2 rolled), cupboard handles (1 knobs, 2 bars, 3 none), a lamp's shade (1 drum, 2 cone, 3 globe), a bed's design (1 panel, 2 slats, 3 rails headboards; 4 platform, 5 upholstered, 6 sleigh, 7 metal frame, never the seed's), a painting's subject (1 sunset, 2 landscape, 3 abstract), what a portrait's sitter wears (1 nothing, 2 glasses, 3 a hat, 4 a beard), a chandelier's design (1 Georgian, 2 Maria Theresa, 3 Basket, 4 Gasolier), a four-poster's (1 Elizabethan, 2 full tester, 3 half tester, 4 canopy, 5 modern, never the seed's), a Tiffany shade (1 cone, 2 dome, 3 irregular), a staircase's shape (1 straight, 2 dog-leg, 3 L-shaped, 4 spiral)",
        }
        /// A second such choice: a table's top, a seat's cushion, what a
        /// cupboard stands on. A plant in a pot may have none (see `pots::BARE`).
        second: whole(0, MOST_COUNT) = 0, clamp |f| f.second.clamp(if f.planted() { BARE } else { 0 }, MOST_COUNT) => {
            help: "dining, side: A rectangular top, or a round one.\nchair, bench, barstool: A bare wooden seat, or one with a cushion.\nsofa: Short legs, or a skirt of upholstery to the floor.\ncupboard, drawers: A plinth set back at the front, or four feet.\nbed: One pillow, or two side by side. As its width has it, as many as fit at 12 microbricks each, so a wider bed has more.\nfourposter: The posts: turned, reeded from 8 microbricks thick, or square.\ntiffany: The glass: rows of pieces, dragonflies round the lower part, or hanging wisteria.",
            mcp: "0 for the seed's: a table top (1 rectangular, 2 round), a seat (1 bare, 2 cushion), what a sofa stands on (1 legs, 2 a skirt) or a cupboard (1 a plinth, 2 feet), pillows (1 or 2), a four-poster's posts (1 turned, 2 reeded, 3 plain), a Tiffany lamp's glass (1 geometric, 2 dragonfly, 3 wisteria)",
        }
        /// Something the kind may have or not: a chair's arms, a side
        /// table's drawer, a bed's footboard. What a kind has unless it is
        /// taken off: a side table's drawer, a picture's mount, a
        /// four-poster's curtains, a staircase's balusters and rail.
        extra: flag = false, of |k| matches!(k, Kind::Side | Kind::Painting | Kind::Portrait | Kind::FourPoster | Kind::Staircase) => {
            help: "dining: Rails low down between the legs. Some seeds have them either way.\ncoffee: A shelf between the legs, a quarter of the way up.\nside: A drawer under the top.\ndesk: Drawers at both ends, with room for knees between. Unticked, one end stands on legs.\nchair: Arms on rails from the front legs to the back.\nbench: A back, as a chair has. The height is then the back's.\nbarstool: A low back. The seat is lower, in the same height.\ncupboard: A row of drawers along the foot.\ndrawers: The top drawer as two small ones.\nbed: A footboard, a little higher than the mattress.\npainting, portrait: A mount between the frame and the picture, in its own colour.\nfourposter: Curtains in panels about 12 microbricks wide along each side, each gathered by its own tie, with a headcloth and a swagged valance. A longer bed has more panels, not wider ones. The curtains and valance can be walked through in the game.\nstaircase: Balusters, a hand rail and newel posts. The rail stays inside the box, so the stair climbs 12 microbricks less.",
            mcp: "stretchers on a dining table, a shelf under a coffee table, a side table's drawer, a desk's second pedestal, a chair's arms, a bench's or a bar stool's back, a drawer row under a cupboard's doors, two small top drawers on a chest, a footboard, a picture's mount, a four-poster's curtains, a staircase's balusters and rail",
        }
        /// Whether its lights shine in the game, or only glow.
        shine: flag = true => {
            help: "Each lamp or flame also carries a real light in the game: a large chandelier up to 24, spread evenly. Unticked, they glow and light nothing.",
            mcp: "whether a lamp's bulb or flames carry a real light in the game as well as glowing (one to a lamp, up to three in a Tiffany lamp, and in a chandelier 8, 16 or 24 by its size, spread evenly over its flames)",
        }
        /// A width of the kind's own parts, in cells: a bench's cushions, laid
        /// as many of this width as its seat has room for (see
        /// `seating::cushions`). Its own field and not a meaning given to
        /// `count`, which is "as many as" and 0 for the size's choice, where
        /// this is a size and is never 0; and not `shine`'s, which every lamp
        /// reads. Added to saves after `shine` (version 3, 2026-11-19); a line
        /// without it keeps [`USUAL_SPAN`].
        span: whole(LEAST_SPAN, MOST_SPAN) = USUAL_SPAN => {
            help: "bench: How wide each seat cushion is, in microbricks. As many whole cushions as fit lie along the seat with a seam of one microbrick between them, and what is left over is shared between the two ends, so a longer bench has more cushions. Wider than the seat, there is one cushion the length of the seat.",
            mcp: "a bench's cushion width in microbricks; as many whole cushions as fit lie along its seat with a one-microbrick seam between them, centred, so a longer bench has more (one cushion at the usual 34 long, two at 68)",
        }
        /// Whether the kind's soft parts have their top edge bevelled with
        /// the game's ramps and corner pieces: a bench's cushions. After
        /// `span` in a save; a line without it is flat.
        bevel: flag = false => {
            help: "bench: Bevels the top edge of each cushion all round with ramps and corner pieces. Unticked, the cushions are flat.",
            mcp: "a bench's cushions bevelled on their top edge with ramps and corner pieces, or flat",
        }
    }
}
