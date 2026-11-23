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
    /// the panes are is not a setting of the glass but the alpha of the
    /// panes' colour (see [`intensity`]).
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
            help: "What stained glass shows: Floral (a rose window laid out as a measured one), Geometric (coloured pieces, random or striped), Grisaille (white quarries with a scroll of leaves leaded over them), Rose (the original rose: a flower of petals about a gold middle, in its own colours, so Period, Rose and Tracery do not apply to it), or Any, which the seed chooses between the Floral rose and coloured pieces. A picture needs a flat face 24 microbricks across; on a smaller face, a dome, a curved band or a ring the glass is coloured pieces, and a picture asked for there is set to Geometric with a note saying why.",
            mcp: "`any`, the rose or coloured pieces as the seed chooses where there is room for a picture and coloured pieces where not; `floral`, a rose window laid out as `rose` (in a tall window the rose at the head over a stem and leaves); `geometric`, coloured pieces laid out as `pattern` says; `grisaille`, white lozenge quarries with a mirrored scroll of stems and leaves leaded over them, bosses where the stems cross and a coloured fillet; or `rose`, the original rose drawn by rule (petals about a gold middle on clear glass and a band of medallions, in a tall window over a stem and leaves) in its own colours and cut as it was before the measured roses, which ignores `period`, `rose` and `tracery`",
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
        /// Which measured rose a Floral picture is laid out as (see
        /// [`rose::Preset`]), held to what the window's size has room for.
        rose: word(Preset, PRESETS) = Preset::Paris => {
            label: "Rose",
            help: "Which measured rose window a Floral picture is laid out as. Paris: rings of 8, 16, 32 and 32 compartments. Chartres: 12, 12 and 24. York: 12 then 24. A smaller window has fewer rings and spokes, a compartment needing 6 microbricks round its inner edge; a note says what it has and from what size it has them all.",
            mcp: "which measured rose a `floral` picture is laid out as: `paris` (rings at 0.12, 0.25, 0.5 and 0.83 of the radius with 8, 16, 32 and 32 spokes), `chartres` (0.2, 0.55, 0.9 with 12, 12, 24) or `york` (0.13, 0.53 with 12, 24); each ring keeps at most 2 pi times its inner radius over 6 spokes, halving them or joining a ring to the next where it has no room, so a larger window has more, and `glass_rose_spokes` and `detail_held_because` tell what was built",
        }
        /// How a Floral rose's outer compartments end (see
        /// [`rose::Tracery`]).
        tracery: word(Tracery, TRACERIES) = Tracery::Petal => {
            label: "Tracery",
            help: "How the rose's outer ring ends. Petal: each compartment in a rounded foil, with a jewel of glass between two where there is room. Wheel: spokes straight to the rim.",
            mcp: "`petal`, the rose's outer compartments each ending in a foil with a jewel between two, or `wheel`, spokes straight to the rim",
        }
    }
}
