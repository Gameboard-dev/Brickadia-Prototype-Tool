//! Glass's settings, each written once (see [`crate::settings`] for what
//! the table becomes, and docs/plan/extending.md for how to add one).

use super::*;
use crate::settings::settings;

/// [`Glass::corners`] held: the most of [`CORNERS`] that is no more than
/// asked (see [`corners`]). A save that asks for 4 or 7 is refused before
/// it gets here (see `report::fields`).
fn corners_kept(g: &Glass) -> i32 {
    corners(g.corners)
}

settings! {
    /// How a form is glazed. Not given, a setting is as glass starts out
    /// (`Glass::DEFAULT`): panes 16 each way, a little over half the 30 by
    /// 18 of the user's greenhouse, so that a dome of radius 30 has some
    /// forty of them; posts and rails 2 wide; and hexagons. How see-through
    /// the panes are is [`Glass::transparency`], one of the game's steps of
    /// glass for every pane.
    ///
    /// Plain, as glass was before the stained kind. Stained starts with
    /// pieces of 8, half a plain pane, so that a round window of radius 12
    /// has three rings of them; a lead of 1, the thinnest that parts every
    /// two pieces (see [`stained::Picture::lead`]); six colours; and a border
    /// of 2, a narrow band that leaves the most of a small face to its
    /// picture.
    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    pub struct Glass, table GlassTable, new is "for glass the editor starts" {
        /// About how wide a pane is, in microbricks: the glass between two
        /// posts. Along a box's length and breadth, along an arch's depth,
        /// across a dome's panes, and round a circle's rings.
        width: whole(LEAST_PANE, MOST_PANE) = 16 => {
            label: "Pane width",
            help: "About how wide each pane is between two posts, 6 to 64 microbricks. The panes are made alike and as near this as a whole number of them allows.",
            mcp: "about how wide each pane is between the posts, in microbricks: along a box's length and breadth, an arch's depth, across a dome's panes and round a circle's rings; the panes along a face, a band or a dome are made alike and as near the asked size as a whole number of them allows",
        }
        /// About how tall a pane is: the glass between two rails. Up a box's
        /// walls, along an arch's curve, and from one ring of a circle to the
        /// next. A dome's panes are as wide as they are tall, and take the
        /// width.
        height: whole(LEAST_PANE, MOST_PANE) = 16 => {
            label: "Pane height",
            help: "About how tall each pane is between two rails, 6 to 64 microbricks. On an arch, along its curve; on a circle, from one ring to the next.",
            mcp: "about how tall each pane is between the rails: up a box's walls, along an arch's curve, from ring to ring of a circle",
        }
        /// How wide an upright bar is, in microbricks: a box's posts, an
        /// arch's ribs, a dome's bars and a circle's spokes.
        post: whole(LEAST_FRAME, MOST_FRAME) = 2 => {
            label: "Post width",
            help: "How wide each upright bar is, 1 to 4 microbricks: a box's posts, an arch's ribs, a dome's bars, a circle's spokes.",
            mcp: "how wide the upright bars are: a box's posts, an arch's ribs, a dome's bars, a circle's spokes; a bar at an angle to the grid is 2 at the least, and a circle's spokes along its axes are a whole number of cells wide (odd about a cell's middle)",
        }
        /// How wide a bar across is: a box's rails, an arch's purlins, the rim
        /// of a dome, and a circle's rings and rim.
        rail: whole(LEAST_FRAME, MOST_FRAME) = 2 => {
            label: "Rail width",
            help: "How wide each bar across is, 1 to 4 microbricks: a box's rails, an arch's purlins, a dome's rim, a circle's rings and rim.",
            mcp: "how wide the bars across are: a box's rails, an arch's purlins, a dome's rim, a circle's rings and rim",
        }
        /// The most corners a dome's windows have, one of [`CORNERS`]: 3
        /// triangles, 5 pentagons, 6 hexagons (with twelve pentagons), 8
        /// octagons (with small squares between them). A dome too small for
        /// windows of so many corners has fewer (see [`tiling::corners_used`]).
        /// Other forms take no notice of it.
        corners: whole(3, 8) = 6, clamp corners_kept => {
            label: "Corners per window",
            help: "The most corners a dome's windows have: 3 for triangles, 5 for pentagons, 6 for hexagons or 8 for octagons. A smaller dome has fewer.",
            mcp: "read for a sphere only, the most corners a dome's windows have: 3 (triangles), 5 (pentagons, the dodecahedron), 6 (hexagons with twelve pentagons among them) or 8 (octagons with small squares between them); 4 and 7 are refused",
        }
        /// How the frame is built (see [`Bars`]).
        frame: word(Bars, BARS) = Bars::Blocks => {
            mcp: "`blocks`, the form's own microbricks, each cell whole frame or whole glass (a sphere is cubes alone, and an arch's curved faces and a circle's outline keep ramps and wedges), or `poles`, poles on grids at the bars' angles, designed and not yet built: set to `blocks`, and `glass_set_because` says why",
        }
        /// Whether a glass box's bottom face is solid frame, as a greenhouse
        /// stands on solid ground; `false` glazes all six faces. The user
        /// asked for "one independent glass inset for each face of the cube.
        /// Six in total" (2026-11-18), so it starts `false`. Other forms, and
        /// a box glazed as one window, take no notice of it.
        floor: flag = false => {
            label: "Solid floor",
            help: "The glass box's bottom face is solid frame, to stand on. Unticked, all six faces are glass. A box glazed as one window has no floor.",
            mcp: "read for a glass box only: 1 makes its bottom face solid frame, to stand on; 0 glazes all six faces",
        }
        /// Plain or stained (see [`stained`]). The user asked for stained glass
        /// as a kind of the Glass texture, and not a texture of its own
        /// (2026-11-19), so it is a setting here and every glazed form takes
        /// it. The settings below are the stained kind's, and plain glass
        /// takes no notice of them.
        kind: word(Kind, KINDS) = Kind::Plain => {
            label: "Kind",
            help: "Plain: panes of one colour in a frame of bars. Stained Glass: pieces of many colours with lead round each, a picture on a flat face 24 microbricks across or more and coloured pieces elsewhere. The form's frame and outline stay as Plain has them.",
            mcp: "`plain`, all of the above, or `stained`: pieces of many colours with lead round each piece, in the same frame and outline as plain glass, cell for cell",
        }
        /// What a stained face shows: a picture, coloured pieces, or one of
        /// the pictures chosen by the seed. A form or a face that cannot carry
        /// a picture has its pieces coloured (see [`settle`]).
        subject: word(Subject, SUBJECTS) = Subject::Any => {
            label: "Subject",
            help: "What stained glass shows, in two families. Abstract, drawn by rule: Cathedral (a great rose window's tracery: a medallion at the middle, radiating lights, foiled roundels round the rim; each seed a different design, more of it as the window grows), Geometric (coloured pieces, random or striped), Grisaille (white quarries with ornament leaded over them, laid out anew by each seed), Rose (the original rose flower in its own colours, so Period does not apply to it), or Any, which the seed chooses between Cathedral and coloured pieces. Pictorial, pictures of things: Generated (a picture drawn from what you type by the generator on this computer, turned into glass and saved with the form), From image (a PNG or JPG file, dropped on the window, turned into glass the same way), and Floral (a rose of compartments, in a tall window over a stem and leaves). A picture drawn by rule needs a flat face 24 microbricks across; a generated or file picture is drawn on a flat face of any size, coarser on a window smaller than the picture keeps all its shapes at, with a line saying so (a picture is generated for a face 20 each way or more). On a dome, a curved band or a ring the glass is coloured pieces, and a picture asked for there is set to Geometric with a note saying why.",
            mcp: "abstract subjects, drawn by rule: `any`, the cathedral rose or coloured pieces as the seed chooses where there is room for a picture and coloured pieces where not; `cathedral`, a great rose window's tracery drawn by compass and rule, its structure chosen by the seed (8 to 24 spokes; a foiled, rosette or wheel medallion; wheel or petal lights with round, pointed, trefoil or twin heads; a second ring of lights or roundels; glass, roundels or trefoils in the spandrels; a rim of roundels touching, roundels on glass or an arcade, their foils of 3 to 6 lobes), any two seeds of a block of 16 differing in at least two of these; exactly symmetric, coloured by symmetry, its lead laid in ramps in front of the glass; more of it as the window grows; on a filled arch over lancets or alone as `window` says; `geometric`, coloured pieces laid out as `pattern` says; `grisaille`, white quarries with ornament leaded over them, laid out anew by each seed (borders of pearls and fillets, a central figure, lattices, scrolls of leaves, coloured bosses); `rose`, the original rose flower drawn by rule (petals about a gold middle, a band of medallions, in a tall window over a stem and leaves) in its own colours, which ignores `period`. Pictorial subjects, pictures of things: `generated`, a picture the local generator draws from the form's prompt (see generate_glass_picture), and `image`, a picture from a PNG or JPG file (see open_glass_image), each made into glass cell by cell, a cell a microbrick of the face taking the picture's mean colour there, neighbouring cells of near colours joined into pieces as `detail` says, and edges the picture draws on a slope cut on the slant as ramps, each brick of glass its own colour, saved with the form; a window smaller than the picture keeps all its shapes at is drawn coarser, with a note; a picture is generated for a window 20 microbricks across each way or more, and until it has a picture the window is coloured pieces; `floral`, a rose of compartments (in a tall window at the head over a stem and leaves)",
        }
        /// About how large a piece of stained glass is, in microbricks: a
        /// quarry's side on a box, the spacing of a round window's rings and
        /// spokes, the width of a piece along a curve (which is
        /// [`stained::ALONG_CURVE`] times as long), and the size a picture's
        /// large parts, its sky or its ground, are cut into. One setting for
        /// all of these, since each is the same thing to the eye, the size of
        /// one piece of glass.
        piece: whole(stained::LEAST_PIECE, stained::MOST_PIECE) = 8 => {
            label: "Piece size",
            help: "About how large each piece of glass is, 4 to 32 microbricks: a box's square quarries, a round window's rings and spokes, how wide a stripe is, the pieces a picture's large parts are cut into. Along a curve a random piece is three times as long.",
            mcp: "about how large a piece of stained glass is, in microbricks",
        }
        /// How wide the lead is, in microbricks: round every piece of a
        /// picture, and the bars between coloured pieces. A setting of its own
        /// and not the plain kind's posts and rails, because lead runs in every
        /// direction round a piece and has no upright and across; and narrower
        /// than a bar by default, since lead is thin beside its glass.
        lead: whole(stained::LEAST_LEAD, stained::MOST_LEAD) = 1 => {
            label: "Lead width",
            help: "How wide the lead round each piece is, 1 to 3 microbricks. Across a greenhouse's curve it is at least 2, as a bar at an angle is.",
            mcp: "how wide the lead is (across a greenhouse's curve at least 2)",
        }
        /// How many colours of the stained set coloured pieces are drawn from,
        /// the first that many (see [`stained::BLUE`]): 4 is the jewel set of
        /// cobalt, ruby, emerald and amber. A picture draws each of its parts in
        /// the colour of what it is, and takes no notice of it.
        colours: whole(stained::LEAST_COLOURS, stained::MOST_COLOURS) = 6 => {
            label: "Colours",
            help: "How many colours of the stained set coloured pieces and stripes are drawn from, 2 to 8; the first four are blue, ruby, emerald and amber. Stripes use every one. A picture colours each part by what it is.",
            mcp: "how many of the stained colours coloured pieces are drawn from (a picture colours its parts by what they are)",
        }
        /// How wide a picture's border is, in microbricks: a band of pieces
        /// round it, square on a box's face and cut by the angle on a round or
        /// arched one, as a medieval window has. 0 for none. Coloured pieces
        /// have none.
        border: whole(0, stained::MOST_BORDER) = 2 => {
            label: "Border",
            help: "A band of pieces round a picture, 0 to 8 microbricks wide: square, with gold corners, on a box's face; cut by the angle round a round or arched window. 0 for none.",
            mcp: "how wide a picture's border of pieces is",
        }
        /// Which pattern of pieces or which picture: Another moves it on.
        seed: seed = 1 => {
            label: "Seed",
            help: "Which pattern of pieces or which picture. Another draws the next one and moves the colours on to the next set.",
            mcp: "which pattern or picture",
        }
        /// How coloured pieces are laid out, random or in stripes (see
        /// [`Pattern`]). Where Any is asked, the form's own: stripes on a band,
        /// random pieces elsewhere (see [`pattern_used`]).
        pattern: word(Pattern, PATTERNS) = Pattern::Random => {
            label: "Pattern",
            help: "How coloured pieces are laid out: Random, each piece its own colour, or Striped, stripes a piece wide with lead between, their colours in an order from the seed that never puts one colour on two stripes side by side. A dome's stripes are rings of panes by height.",
            mcp: "`random`, each piece its own colour, or `striped`, stripes a `piece` wide with lead between, their colours in an order drawn from the seed that uses every colour and never puts one colour on two stripes side by side (on a sphere or a dome its panes in rings by height); where `subject` is `any`, a greenhouse or a spline's band is striped and every other form random, and the workspace tells the pattern drawn as `glass_pattern_used`",
        }
        /// Which way stripes run (see [`Direction`]).
        direction: word(Direction, DIRECTIONS) = Direction::Along => {
            label: "Direction",
            help: "Which way stripes run: along or across a curved band's curve; upright, level or diagonal on a flat window. Diagonal stripes are for flat windows; a band asked for them is striped along its curve, with a note.",
            mcp: "which way stripes run: `along` or `across` a band's curve, or on a flat window `along` upright, `across` level or `diagonal` at 45 degrees (its slant from the seed); a band asked for `diagonal` is striped `along`, and `glass_set_because` says why",
        }
        /// Which period's colours random pieces and a picture are drawn in
        /// (see [`palette`]): each colour's share of the glass as measured on
        /// photographed windows of the period. Mixed, the start, is stained
        /// glass as it was before the periods, so that a form saved before
        /// them is coloured as it was (the user, 2026-11-20: "Period
        /// palettes: 13th, 14th and 15th century and grisaille").
        period: word(Period, PERIODS) = Period::Mixed => {
            label: "Period",
            help: "Which period's colours random pieces and a picture are drawn in, each colour as much of the glass as on real windows of the time. Mixed: windows of every period, from the Colours count. 13th century: deep blue and ruby, more colour than white. 14th: paler, with yellow. 15th: mostly white touched with yellow. Grisaille: nine tenths white. Stripes take every colour evenly; a Grisaille subject is always in grisaille's, and a Rose in its own.",
            mcp: "`mixed` (as before the periods, from `colours`), `thirteenth`, `fourteenth`, `fifteenth` or `grisaille`: which period's colour shares random pieces and a picture are drawn in, measured on real windows (the 13th century over half blue and red, the 15th over half white and yellow, grisaille nine tenths white); stripes ignore it, a `grisaille` subject is always in grisaille's, and a `rose` in its own",
        }
        /// What a cathedral window on a filled arch is below its rose (see
        /// [`cathedral::Window`]): the user wanted cathedral windows as types
        /// of the filled Arch, not a form of their own (2026-11-22).
        window: word(cathedral::Window, cathedral::WINDOWS) = cathedral::Window::Lancets => {
            label: "Window type",
            help: "What a Cathedral arched window is. Lancets: Gothic tracery, the arch split into two arches and again, a roundel over each two, the rose in the first, pointed lancets the last, joined by the arches' bars with no transom. Rose: the rose alone, as large as the arch has room for, on glazed ground. A round window is a rose alone.",
            mcp: "read for a filled arch glazed in `cathedral`: `lancets`, Gothic tracery (the arch split in two and again, a roundel over each two, the rose in the first, pointed lancets the last, no transom), or `rose`, the rose alone on glazed ground; a tall arch only (more than 2.2 half widths tall) has room for lancets",
        }
        /// How high the two arches under a Cathedral arched window's rose
        /// stand, in percent (see [`cathedral::share`] for the ends): lower
        /// gives the rose more room. 60 is the window as it was before the
        /// setting (the user, 2026-11-24: "a slider which determines the
        /// height of the arches beneath the main rose so it's dynamic").
        lower_arches: whole(0, 100) = 60 => {
            label: "Lower arches' height",
            unit: "%",
            help: "How high the two arches under the rose stand. Lower gives the rose more room, and more detail with it. 100: they spring where the main arch does, and the rose is as small as that leaves it. 0: the rose is as wide as the arch, the arches pushed down beneath it, cutting their lancets at the sill in a short window. The arches below them keep their own proportions.",
            mcp: "read for a filled arch glazed in `cathedral` with `lancets` and tall enough for them: how high the two arches under the rose stand, in percent; 100 springs them where the arch does, leaving the rose a third of the arch's half width on a round head, and lower pushes them down to give the rose room, until at 0 the rose is as wide as the arch (its middle on the arch's springing) and is planned with the detail a rose alone of that size has; in a short window the lancets under it may then spring below the sill, which cuts them; the smaller arches further down keep their own proportions",
        }
        /// How see-through every pane is, in the game's eleven steps of
        /// glass ([`tenths_clear`]): 0 glass not seen through, 10 wholly
        /// clear. The editor colours every pane of plain or stained glass
        /// in the alpha of this step ([`alpha_clear`]), over its colour's
        /// own; the lead and the frame stay opaque. It changes no brick
        /// and no colour number, so a change of it builds nothing (see
        /// [`Glass::uncoloured`]). The user, 2026-11-23: "there should be a
        /// slider for transparency for windows because they are too
        /// transparent for the game right now".
        transparency: whole(0, 10) = USUAL_TRANSPARENCY => {
            label: "Transparency",
            help: "How see-through every pane is, in the game's steps of glass: 0 is glass you cannot see through, 10 wholly clear. It sets every pane of the window at once, over each colour's own alpha; the lead and the frame stay solid.",
            mcp: "how see-through every pane of plain or stained glass is, in the game's steps of glass: 0 glass not seen through, 10 wholly clear; it sets the alpha every pane is drawn and written with, over each colour's own alpha, and the lead and frame stay opaque; a change of it builds nothing",
        }
        /// How much of a picture's colour a window drawn from it keeps (see
        /// [`super::pixels::joined_within`]): at the top, every cell its own
        /// colour, the mean of the picture it covers; each step down joins
        /// neighbouring cells a hundredth further apart in Oklab into one
        /// piece of their mean colour. The user asked for it (2026-11-23: "It
        /// should have a sensitivity slider"), with higher meaning finer ("the
        /// highest detail level ... should basically be the maximum fidelity
        /// representation of the colours and contours in the input image"),
        /// and named it Detail. It starts at 16, joining only colours under
        /// 0.04 apart, twice the least difference the eye sees: faithful
        /// first, with a photograph's grain and a generated picture's soft
        /// shading joined (see docs/features.md for the pictures it was
        /// chosen from).
        detail: whole(0, super::pixels::MOST_DETAIL) = 16 => {
            label: "Detail",
            help: "How finely a generated or file picture's colours are kept, 0 to 20. Higher keeps finer differences in colour; at the top every cell keeps its own colour, the mean of the picture it covers. Lower joins neighbouring cells of near colours into fewer, larger pieces of one colour. A larger window keeps more of the picture: each cell covers less of it.",
            mcp: "read for a `generated` or `image` subject: how finely the picture's colours are kept, 0 to 20; at 20 every cell keeps its own colour (the mean of the picture it covers), and each step down joins neighbouring cells a hundredth further apart in Oklab into one piece of their mean colour (0.2 at 0)",
        }
    }
}
