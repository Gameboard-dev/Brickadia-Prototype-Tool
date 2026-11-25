//! The Landscape's settings, each written once: its field, its save
//! default and a new lawn's, its range, its place in the save line (the
//! order of the entries), its label and help in the panel, and its
//! sentence for MCP. See [`crate::settings`] for what the table becomes,
//! and docs/plan/extending.md for how to add a setting.

use super::*;
use crate::settings::settings;

/// [`Grass::facing`] held: -1 for none yet, or a heading in degrees.
fn facing_kept(g: &Grass) -> i32 {
    if g.facing < 0 { -1 } else { g.facing % 360 }
}

/// [`Grass::river`] held: rivers a stud wide at the least
/// ([`PLATE_RIVER`]), so that their beds are whole plates, and why is said
/// where a narrower one was asked (`State::river_note`).
fn river_kept(g: &Grass) -> i32 {
    g.river.clamp(PLATE_RIVER, RIVER.1)
}

/// [`Grass::shore`] held: whole studs (five cells) to the nearest, so that
/// the sand is whole blocks of plates; why is said where another width was
/// asked (`State::shore_note`).
fn shore_kept(g: &Grass) -> i32 {
    let shore = g.shore.clamp(SHORE.0, SHORE.1);
    (shore + crate::studded::STUD / 2) / crate::studded::STUD * crate::studded::STUD
}

/// A River or Pond depth held: no deeper than **Max depth** less how far
/// below the lawn the water stands, which is as deep as the ground under
/// the lawn's own water may be dug, and less the two cells the soil's top
/// is over the ground ([`SOIL_OVER`], rounded); why is said where it was
/// asked (`State::water_depth_note`). 0, as dug, is kept.
fn water_depth_kept(g: &Grass, depth: i32) -> i32 {
    let depth = depth.clamp(0, WATER_DEPTH.2);
    let room = g.depth.clamp(DEPTH.0, DEPTH.1) - g.water.clamp(0, MOST_WATER) - SOIL_OVER.round() as i32;
    if depth == 0 || g.water <= 0 { depth } else { depth.min(room.max(1)) }
}

/// [`Grass::river_depth`] held: see [`water_depth_kept`].
fn river_depth_kept(g: &Grass) -> i32 {
    water_depth_kept(g, g.river_depth)
}

/// [`Grass::pond_depth`] held: see [`water_depth_kept`].
fn pond_depth_kept(g: &Grass) -> i32 {
    water_depth_kept(g, g.pond_depth)
}

/// The most hanging points a floating island's underside may have ([`Grass::tips`]).
const MOST_TIPS: i32 = 12;

/// The least and most of [`Grass::area`]: a quarter of the size the dots
/// were laid out at to four times it, each way. At four times the lawn a
/// new landscape starts at is some 860 by 570, near the 1000 by 800 that
/// the timings are taken on (docs/performance.md); a quarter, 54 by 36, a
/// small garden.
pub const AREA: (i32, i32) = (25, 400);

/// The least and most of [`Grass::fall`], and what it starts at: from just
/// past the underside's tip to five times a player's height past it; a
/// player's height (25) at the start, so the fall clearly passes the rock.
pub const FALL: (i32, i32, i32) = (4, 125, 25);

/// The least and most of [`Grass::tree_height`] either end may be, and
/// where they start: 34, the least a landscape's tree was (a sapling of a
/// pine, a birch or a palm is still one, see `land::variety`), and 130, the
/// most a broadleaf tree was, five times a player.
pub const TREE_HEIGHT: (i32, i32, i32, i32) = (20, 250, 34, 130);

/// The least and most of [`Grass::trunk`], as Trunk width, where they
/// start too: a sapling's least to a veteran's most (see `land::Age::girth`).
pub const GIRTH: (i32, i32) = (70, 150);

/// Where [`Grass::lean`] starts: a palm a little off upright to one leaning
/// as far as a palm grown out over a beach.
pub const LEAN: (i32, i32) = (40, 100);

/// Where [`Grass::ivy`] and [`Grass::vines`] start: the ivy of a sapling's
/// least to a veteran's most, and the vines the same, which never hang to
/// the ground (see `land::variety`).
pub const IVY: (i32, i32) = (10, 100);
pub const VINES: (i32, i32) = (30, 85);

settings! {
    /// A Landscape form's own settings: the lawn, its water, its ground and
    /// what Randomize last made of it. Its blades' length is the form's
    /// `rise`, its reach to each side of its line the form's `radius`, its
    /// outline the form's points (`closed` filled, `protrude` with sharp
    /// corners) and the touches of its brush the form's `pulls`.
    ///
    /// Until 2026-11-18 a lawn was the Plant form's grass, and these were kept
    /// in fields of the form meant for other things: the blades' density in
    /// a tree's fullness, the water in its count, the cliffs in a pine's
    /// baubles, raised ponds in `tube`, reeds in `depth` less one, a frozen
    /// pond in `fill`, and blades walked through in a tree's extras, inverted
    /// (docs/plan/audit-editor.md, finding 4). Each needed a comment where it
    /// was read, and a lawn made a hedge carried its water along.
    #[derive(Clone, Copy, Debug, PartialEq)]
    pub struct Grass, table GrassTable, new is "for a lawn the editor starts" {
        /// which lawn: any number, each other blades and stones on the same ground
        seed: seed = 1 => {
            help: "Which lawn: other blades and stones on the same ground. Each whole number is a different one.",
            mcp: "which lawn: any whole number, each other blades and stones on the same ground",
        }
        /// how far below the lawn water stands, 0 for none, to [`MOST_WATER`]
        water: whole(0, MOST_WATER) = 3 => {
            label: "Water stands this far below it",
            help: "How far below the lawn water stands in a hollow, 0 to 40 microbricks. 0 is no water.",
            mcp: "how far below the lawn water stands, 0 for none. The ground may be dug below the lawn's level: a hollow deeper than `water` is a pond, with sand at its bank, stones on its bed, water to the level, and reeds round it as thickly as `reeds` says",
        }
        /// How readily steep ground is a cliff, 0 for never to [`MOST_CLIFFS`].
        /// A lawn the editor starts has cliffs at the middle setting, where its
        /// ground is made steep; one from MCP has none unless asked, since a
        /// program describes the ground it wants and cliffs are a choice it
        /// makes (`State::usual_landscape`).
        cliffs: whole(0, MOST_CLIFFS) = 0, new 2 => {
            label: "Cliffs",
            help: "How readily steep ground is bare soil and rock, 0 to 3. At 0 grass grows on any slope.",
            mcp: "how readily steep ground is a cliff, 0 for never: past a first steepness the ground is bare soil and past a second it is rock in ledges, at 52 and 68 degrees for 1, 45 and 61 for 2, 36 and 53 for 3",
        }
        /// whether a hollow on raised ground holds a pond of its own, with a stream and falls from it
        raised: flag = false => {
            label: "Raised ponds, with streams and waterfalls",
            help: "A hollow on raised ground holds a pond of its own, with a stream down to lower water. Unticked, all the water stands at one height.",
            mcp: "raised ponds: a hollow on raised ground holds a pond of its own, each at the height its own rim gives it, and a stream runs downhill from it to the nearest water that stands lower, going over any cliff on the way as a waterfall with white water where it lands (the levels follow the sculpted ground; none is typed)",
        }
        /// How thickly reeds stand round the water, 0 to 10: a few from MCP, a
        /// few more in a lawn the editor starts, as with `cliffs`.
        reeds: whole(0, 10) = 1, new 2 => {
            label: "Reeds round the water",
            help: "How thickly reeds stand round a pond, 0 to 10.",
            mcp: "how thickly small stands of curving reeds stand round a pond",
        }
        /// whether its water is written as ice in the game
        frozen: flag = false => {
            label: "Frozen pond (ice to stand on)",
            help: "The pond's water is ice that a player can stand on. Choosing the Winter climate ticks it, and any other unticks it.",
            mcp: "its water is written as ice, with collision on",
        }
        /// whether its tufts of grass are written to be walked through in the game
        passable: flag = true => {
            label: "Blades can be walked through in the game",
            help: "Players walk through the tufts of grass in the game and stand on the plates.",
            mcp: "1 writes its tufts of grass with collision off so a player walks through them onto the plates, and 0 makes them solid",
        }
        /// Randomize: how thickly it plants trees, 0 to 100
        foliage: whole(0, 100) = 50 => {
            label: "Trees", unit: "%",
            help: "How thickly Randomize plants trees, in groves of one kind.",
            mcp: "how thickly randomize_lawn plants trees, kept with the lawn so that the next call goes on from it",
        }
        /// Randomize: which landscape it made last, 0 for none yet
        landscape: seed = 0 => {
            mcp: "which landscape randomize_lawn made last, 0 for none, kept so that the next call goes on from it",
        }
        /// Randomize: which way its fall faces, in degrees round from the x
        /// axis, or -1 until the first press, which takes the view's. Kept so
        /// that another press composes for the same view (the user, 2026-11-18).
        facing: whole(-1, 359) = -1, clamp facing_kept => {
            mcp: "the way its fall faces, in degrees round from x, -1 for none yet; randomize_lawn sets it and keeps it for the next call",
        }
        /// Whether its ground slopes down to the floor at its outline (see
        /// [`edged`]). On for a new lawn: the user asked whether a
        /// landscape's edges could be pinned to the ground with a slope, so
        /// that it no longer seems to hover (2026-11-18). Until then the
        /// ground kept its height to the outline, and raised ground ended in
        /// a skin of soil two cells thick standing in the air.
        edge: flag = true => {
            label: "Slope down to the ground at the edges",
            help: "The ground slopes down to the floor at the outline, so a raised lawn meets the world on a bank. Unticked, it keeps its height to the edge.",
            mcp: "its ground slopes down to the floor at its outline, so that raised ground meets the world on a bank and does not stand on a wall of soil; 0 keeps the ground at its height to the outline",
        }
        /// How steep that slope is, as a grade: cells down for every hundred
        /// across, [`LEAST_SLOPE`] to [`MOST_SLOPE`].
        slope: whole(LEAST_SLOPE, MOST_SLOPE) = USUAL_SLOPE => {
            label: "Edge slope", unit: "%", log: true,
            help: "How steep the bank at the edge is: 50% is 1 down for 2 across, 100% is 45 degrees, 1000% near vertical. Above 100% a player cannot walk up it. Steeper, lowering the ground grows the landscape by less.",
            mcp: "how steep that bank is, in cells down for every hundred across, so 50 is one in two, 100 is 45 degrees (the steepest a player walks up) and 1000 near vertical; the bank reaches in from the outline as far as the ground is high divided by the slope",
        }
        /// How rough raised and dug ground is, 0 for smooth to 100 for rugged
        /// (see [`roughened`]); [`USUAL_ROUGH`] unless given.
        rough: whole(0, 100) = USUAL_ROUGH => {
            label: "Roughness", unit: "%",
            help: "How rough raised and dug ground is: 0% is smooth slopes, higher breaks them into terraces of uneven steps with lumps and dips. Level ground stays level.",
            mcp: "how rough raised and dug ground is, breaking a hill's flanks into terraces of uneven steps with lumps and dips; level ground stays level",
        }
        /// How wide its rivers and streams are, as a percentage of their base
        /// width ([`RIVER`]): the streams from raised ponds at once, and
        /// Randomize's river when it next makes one.
        river: whole(RIVER.0, RIVER.1) = RIVER.2, clamp river_kept => {
            label: "River width", unit: "%",
            help: "How wide rivers and streams are, as a share of a base width that grows with the landscape's size past the lawn a landscape starts at: 150% there is a stream of five cells of water, and twice as wide on a landscape twice as large. Streams from raised ponds change at once; Randomize's river on the next press. 150% at the least, a stream a stud (five microbricks) across, so that its bed is whole plates: a narrower width is set to 150%, and a line says why.",
            mcp: "how wide rivers and streams are, as a percentage of a base width that grows with the landscape's size past the 216 by 144 a landscape starts at (150 there is a stream of five cells of water); a stream from a raised pond widens at once, the rest at the next randomize_lawn. It is 150 at the least (a stream a stud across, so that its bed is whole plates): a smaller one given is set to 150, and get_workspace's `river_set_because` says what was asked and why",
        }
        /// How large the ponds Randomize digs are, as a percentage of their
        /// base size ([`RIVER`]).
        pond: whole(POND.0, POND.1) = POND.2 => {
            label: "Pond size", unit: "%",
            help: "How large the ponds Randomize digs are, as a share of a base size that grows with the landscape's size past the lawn a landscape starts at. Used on the next press.",
            mcp: "how large the ponds randomize_lawn digs are, as a percentage of a base size that grows with the landscape's size past the 216 by 144 a landscape starts at",
        }
        /// Whether the leaves, needles, petals and mushroom caps of every plant
        /// Randomize sets on it are written to be walked through in the game,
        /// their trunks, stems (a mushroom's too) and stumps solid: each plant's own **Leaves can
        /// be walked through** set from here (the user, 2026-11-19).
        soft: flag = true => {
            label: "Leaves can be walked through in the game",
            help: "Players walk through the leaves, needles, petals and mushroom caps of every plant Randomize sets on this landscape. Trunks, stems (a mushroom's too) and stumps stay solid. Plants you have changed keep their own tick.",
            mcp: "the plants randomize_lawn sets are written with their leaves, needles, petals and mushroom caps walked through, their trunks, stems (a mushroom's too) and stumps solid; changing it changes the plants it set that have not been changed since",
        }
        /// Randomize: which plants it grows (see [`land::Climate`])
        climate: word(land::Climate, land::CLIMATES) = land::Climate::Temperate => {
            label: "Climate",
            help: "The ground's colours and which plants Randomize grows, in one choice. Temperate: broadleaf trees and pines, bushes, flowers, fungi under the trees, on a lawn. Meadow and Dry grassland: the same plants on paler or drier grass. Autumn: the same, its trees in autumn colours. Winter: the same under snow, with no flowers, and the pond frozen. Mediterranean: cypress and date palm, yucca, agave, on olive green. Desert: cacti, yucca and Joshua trees, on sand. Tropical: a jungle in layers, kapok and palms over bananas, tree ferns and bamboo, dense ground plants (monstera, elephant ears, hibiscus, heliconias, birds of paradise), and orchids and lianas on the trunks, on dark green. Colours you set yourself are replaced by the climate's, and a line says so; change them again in the colours after. A landscape Randomize planted is planted again with the new climate's plants, on the same ground: plants you changed or added yourself stay, and one Ctrl+Z takes back the climate and the planting together.",
            mcp: "`temperate`, `autumn`, `desert`, `dry`, `meadow`, `mediterranean`, `tropical` or `winter`: which plants randomize_lawn grows and the ground's colours, one choice. Autumn, dry, meadow and winter grow the temperate plants, autumn's trees in autumn colours and winter's pines under snow with no flowers; winter freezes the pond. Tropical grows a jungle in layers: kapoks and palms, bananas, tree ferns and bamboo under them, dense ground plants, and lianas and orchids on the trunks. Changed by update_form, the ground takes the new climate's colours at once (sand for the desert, an olive green for the Mediterranean, a dark green for the tropics), whatever colours it had, unless `colour` is given in the same call; and a landscape randomize_lawn planted is planted again with the new climate's plants on the same ground, from its last seed (the plants it set and nobody changed are replaced, the rest stay; they are built behind the window, see get_jobs)",
        }
        /// Randomize: how thickly it plants bushes, flowers and fungi, 0 to 100
        bushes: whole(0, 100) = 50 => {
            label: "Bushes", unit: "%",
            help: "How thickly Randomize plants bushes, in clumps and short rows of one kind.",
            mcp: "how thickly randomize_lawn plants bushes",
        }
        flowers: whole(0, 100) = 50 => {
            label: "Flowers", unit: "%",
            help: "How thickly Randomize plants flowers, in drifts of one kind with the kinds that grow beside it.",
            mcp: "how thickly randomize_lawn plants flowers",
        }
        fungi: whole(0, 100) = 50 => {
            label: "Fungi", unit: "%",
            help: "How thickly Randomize grows fungi in the shade of the trees they live with, and brackets on large trunks. Only trees that host them have any.",
            mcp: "how thickly randomize_lawn grows fungi",
        }
        /// Whether it is a floating island: under its ground, in place of the
        /// slope at its edge, a rocky underside of lumps and ridges hanging to
        /// a craggy point or several (see [`underside`]). The user, 2026-11-19.
        island: flag = false => {
            label: "Floating island",
            help: "Makes the landscape a floating island: in place of the slope at its edge, a rocky underside of lumps and ridges hanging to a craggy point or several, shaped by the seed. It floats on purpose, so its edge is not brought down to the ground. The plants Randomize set are planted again on the island's ground, so that none is left in the air where the slope was.",
            mcp: "a floating island, a rocky underside of lumps, ridges and hanging tips in place of the slope at its edge, which floats on purpose and is not brought down to the ground",
        }
        /// How far a floating island's underside hangs down, as a percentage
        /// of the island's narrower width: [`PROTRUDE`]'s least to its most.
        protrude: whole(PROTRUDE.0, PROTRUDE.1) = PROTRUDE.2 => {
            label: "Protrusion", unit: "%",
            help: "How far the floating island's underside hangs down, as a share of the island's narrower width.",
            mcp: "how far that underside hangs, as a percentage of the island's narrower width",
        }
        /// How deep under its level its ground may be dug, in cells: [`DEPTH`].
        depth: whole(DEPTH.0, DEPTH.1) = DEPTH.2 => {
            label: "Max depth",
            help: "How deep the ground may be dug below the landscape's level, by the brush and Randomize. Digging grows the landscape outward by its slope down to the deepest ground, so this also caps how far it grows. Dug deeper, the ground stops here, and a note below says so.",
            mcp: "how deep the ground may be dug, which caps how far the landscape grows outward when lowered (no further than depth over the slope); dug deeper, the ground stops at it, and get_workspace's `depth_held_because` says so",
        }
        /// How curvy its edge is, 0 for straight between the dots with square
        /// corners to 100 (see [`USUAL_CURVY`]).
        curvy: whole(0, 100) = USUAL_CURVY => {
            label: "Curviness", unit: "%",
            help: "How curvy the edge is: 0% straight between the dots with square corners; higher rounds the corners, the edge passing inside them, and past 30% the edge wobbles naturally, by the seed. The dots stay on the edge.",
            mcp: "how curvy the edge is, straight between the points with square corners at 0, rounded towards the smooth curve the points pull towards by 30, which passes inside the corners, and wobbling up to 6 in and out past it, by the seed; get_workspace's `landscape_edge` gives where the edge is at each point",
        }
        /// How wide the sand is round ponds and streams, in cells from the
        /// water: [`SHORE`]. It rises a little away from the water (see
        /// `shore_rise`), so a bank steeper than that ends it sooner.
        /// The user, 2026-11-20: "they can both be set wider (wider shores,
        /// wider rivers)".
        shore: whole(SHORE.0, SHORE.1) = SHORE.2, clamp shore_kept => {
            label: "Shore width",
            help: "How wide the sand is round ponds and streams, in microbricks from the water. A steep bank ends it sooner: the sand rises only gently from the water. It is whole studs, five microbricks each: another width is set to the nearest, and a line says why.",
            mcp: "how wide the sand is round ponds and streams, in cells from the water; it rises gently from the water, so a steep bank ends it sooner. It is whole studs (multiples of 5) to the nearest: another width given is set to that, and get_workspace's `shore_set_because` says what was asked and why",
        }
        /// How deep the water of its rivers and streams is, in cells, 0 for
        /// as the ground was dug: [`WATER_DEPTH`]. The user, 2026-11-22: "There
        /// is still no pond/river depth slider"; a player is 25 cells tall,
        /// and the water stood one to two cells deep in a stream. See
        /// `water::deepened`.
        river_depth: whole(0, WATER_DEPTH.2) = 0, new WATER_DEPTH.0, clamp river_depth_kept => {
            label: "River depth",
            help: "How deep rivers and streams are in their middles, in microbricks: a player is 25 tall. Their banks under the water are as steep as that depth needs. 0 leaves them as the ground was dug. Randomize picks one when it makes the river. No deeper than Max depth less where the water stands and two more: a deeper one is set to that, and a line says why.",
            mcp: "how deep rivers and streams are in their middles, in cells (a player is 25 tall), with banks under the water as steep as that needs; 0 leaves the water as deep as the ground was dug. Narrow water is a river's, and a stream's from a raised pond. randomize_lawn picks one. No deeper than `depth` less `water` and 2 (the soil's top over the ground): a deeper one given is set to that, and get_workspace's `water_depth_held_because` says what was asked and why",
        }
        /// How deep the water of its ponds is, in cells, 0 for as the ground
        /// was dug: [`WATER_DEPTH`]. See [`Grass::river_depth`].
        pond_depth: whole(0, WATER_DEPTH.2) = 0, new WATER_DEPTH.1, clamp pond_depth_kept => {
            label: "Pond depth",
            help: "How deep ponds are in their middles, in microbricks: a player is 25 tall. A pond too small for that depth is as deep as its banks reach. 0 leaves them as the ground was dug. Randomize picks one when it makes the ponds. No deeper than Max depth less where the water stands and two more: a deeper one is set to that, and a line says why.",
            mcp: "how deep ponds are in their middles, in cells (a player is 25 tall), with banks under the water steep enough to reach it six cells from the shore (a pond too small is as deep as that reaches); 0 leaves the water as deep as the ground was dug. randomize_lawn picks one. No deeper than `depth` less `water` and 2: a deeper one given is set to that, and get_workspace's `water_depth_held_because` says what was asked and why",
        }
        /// How much of its level grass has tufts of blades over the plates, 0
        /// for bare plates to 100 for every tuft. The ground is always the
        /// game's studded plates (see [`plated`]); until 2026-11-22 it could be
        /// microbricks under blades instead, a fourteen times as many bricks,
        /// and the plates had tufts on one in eight places or none. The user,
        /// 2026-11-22: one style, plates with grass tufts on top and a
        /// coverage slider, "so not all the ground need be covered".
        coverage: whole(0, 100) = USUAL_COVERAGE => {
            label: "Grass coverage", unit: "%",
            help: "How much of the grass has tufts of blades standing on its plates: 0% is bare studded plates, 100% a tuft at every place one can stand. Only on level plates of grass, not on ramps, sand or rock.",
            mcp: "how much of the level grass has tufts of blades standing on its plates, 0 for bare plates to 100 for a tuft everywhere one can stand",
        }
        /// Randomize: how much of the ground it covers with grass, about
        /// which each press sets [`Grass::coverage`] (see `land::cover`).
        /// The user, 2026-11-22: a grass intensity among Randomize's
        /// options that can be seen, where How thick it grows and Lean
        /// could not.
        cover: whole(0, 100) = USUAL_COVERAGE => {
            label: "Grass", unit: "%",
            help: "How much of the ground Randomize covers with tufts of grass: each press sets Grass coverage to about this, up to ten either way. 0% is bare plates and 100% grass everywhere.",
            mcp: "how much of the ground randomize_lawn covers with tufts of grass: each call sets `coverage` to about this, up to ten either way (0 and 100 exactly)",
        }
        /// How far apart a floating island's hanging points are pulled, 0 to
        /// 100 (see [`underside`]): at 0 where the seed puts them among the
        /// lumps, as before there was a choice. The user, 2026-11-22: "pull
        /// hanging points apart so each stalactite reads on its own at high
        /// Protrusion".
        separation: whole(0, 100) = 0, new 40 => {
            label: "Separation", unit: "%",
            help: "How far apart the floating island's hanging points are pulled: higher, each stands further from the others and is narrower, and the rock between them is shallower, so that each point reads on its own. Clearest at a high Protrusion.",
            mcp: "how far apart a floating island's hanging points are pulled: higher sets each as far from the others as the island lets it, narrower, with shallower rock between them",
        }
        /// How many hanging points a floating island has, 0 for one to three
        /// by the seed, as before there was a choice (see [`underside`]).
        tips: whole(0, MOST_TIPS) = 0, new 3 => {
            label: "Points",
            help: "How many hanging points the floating island's underside has, 1 to 12; 0 lets the seed choose one to three. More points are narrower, to fit side by side.",
            mcp: "how many hanging points a floating island's underside has, 0 for one to three by the seed",
        }
        /// The landscape's size, as a percentage of the size it was laid out
        /// at: changed, the editor moves its dots and the touches of its
        /// brush out from, or in towards, their middle by as much, and widens
        /// or narrows each touch's range with them, so that the whole
        /// landscape grows or shrinks at once and keeps its shape (heights
        /// are left as they are). The user, 2026-11-22: "one slider for the
        /// whole landscape's size", in place of dragging each dot. Nothing
        /// is built from it: the dots and touches it moved are the
        /// landscape, and it is kept to say how far they were moved.
        /// The landscape's size, as a percentage of the size it was laid out
        /// at: changed, the editor moves its dots and the touches of its
        /// brush out from, or in towards, their middle by as much, and widens
        /// or narrows each touch's range with them, so that the whole
        /// landscape grows or shrinks at once and keeps its shape (heights
        /// are left as they are). The user, 2026-11-22: "one slider for the
        /// whole landscape's size", in place of dragging each dot. Nothing
        /// is built from it: the dots and touches it moved are the
        /// landscape, and it is kept to say how far they were moved.
        area: whole(AREA.0, AREA.1) = 100 => {
            label: "Area Size", unit: "%",
            help: "The whole landscape's size, as a share of the size it was laid out at: its dots and the touches of its brush move out from their middle, or in, with their ranges, so that it grows or shrinks and keeps its shape. Heights stay as they are.",
            mcp: "the whole landscape's size, as a percentage of the size it was laid out at: a change moves its points and its pulls out from their middle (or in) by as much and scales each pull's range with them, keeping its shape and leaving heights alone. add_form takes the points given as 100",
        }
        /// How far a fall off a floating island drops past the island's
        /// lowest rock before it is spray, in cells ([`FALL`]). The user,
        /// 2026-11-22: "You should be able to configure the falloff extent
        /// for longer waterfalls off the edge of an island". It stopped 8
        /// cells under the lip, beside the rock.
        fall: whole(FALL.0, FALL.1) = FALL.2 => {
            label: "Fall length",
            help: "How far a waterfall off the floating island's edge falls past the lowest of its rock before it turns to spray, in microbricks.",
            mcp: "how far a waterfall off a floating island's edge falls past the island's lowest rock before it is spray, in cells",
        }
        /// Randomize: how high its terrain stands, as a percentage of
        /// [`terrain::usual_height`] for the landscape's size: 0 for level
        /// ground. It took the place of Hill size (2026-11-23), whose hills
        /// were a few raised cosines on level ground: the terrain's breadth
        /// goes by the landscape's size, so its height is the one thing
        /// left to choose (the user: "proper hills come with" a real
        /// terrain, in place of an uncapped Hill size).
        relief: whole(0, 400) = 100 => {
            label: "Terrain height", unit: "%",
            help: "How high Randomize's terrain of hills, ridges and valleys stands, as a share of a height that grows with the landscape's size: 100% is about 26 microbricks on the lawn a landscape starts at and 103 on one 1000 by 800. Its hills are always about half the landscape across. 0% is level ground. Used on the next press.",
            mcp: "how high randomize_lawn's terrain of hills, ridges and valleys stands, as a percentage of a height that grows with the landscape's size (100 is about 26 cells on 216 by 144 and 103 on 1000 by 800; its largest hills are about half the landscape across); 0 is level ground",
        }
        /// Randomize: the least and the most tall its trees are, in cells,
        /// whatever their kind (see `land::Ranges`). The user, 2026-11-22:
        /// "Let the user configure the minimum height globally using a
        /// slider", in place of each kind's own least (an oak 60, a beech
        /// 85), and 2026-11-23: "The trees which do spawn are exactly the
        /// same size, and there is no minimum or maximum tree height". The
        /// most is held to the landscape's size, so that a small lawn's
        /// trees are in scale with it; each tree is between them by its age.
        tree_height: range(TREE_HEIGHT.0, TREE_HEIGHT.1) = [TREE_HEIGHT.2, TREE_HEIGHT.3] => {
            label: "Tree height",
            help: "The least and the most tall Randomize's trees are, in microbricks, whatever their kind: a player is 25 tall. Each tree is between them by its age, saplings near the least and old trees near the most. A small landscape's trees stop short of the most, in scale with it. A kapok stands in the top third, over the palms and the understorey. Used on the next press.",
            mcp: "the least and the most tall randomize_lawn's trees are, in cells, whatever their kind (a player is 25 tall): each tree is between them by its age, a small landscape's stopping short of the most, in scale with it, and a kapok in the top third. The least is no more than the most: two given the other way round are taken as the range between them",
        }
        /// Randomize: the least and the most of its trees' trunk widths, as
        /// Trunk width (100 is what is usual for a tree's kind and height),
        /// each by its age: a sapling's slender, a veteran's thick.
        trunk: range(GIRTH.0, GIRTH.1) = [GIRTH.0, GIRTH.1] => {
            label: "Trunk width", unit: "%",
            help: "The least and the most of the trunks of Randomize's trees, as a share of what is usual for a tree's kind and height. Young trees are near the least and old ones near the most. Used on the next press.",
            mcp: "the least and the most of randomize_lawn's trees' trunk widths, as a percentage of what is usual for the kind and height (each plant's `girth`): young trees near the least, old ones near the most",
        }
        /// Randomize: the least and the most its palms lean, as the Plant's
        /// Bend: 0 upright to 100 leaning as a coastal palm does over a
        /// beach (see `tree::palm`). The user, 2026-11-23: "The lean on palm
        /// trees is also imperceptible".
        lean: range(0, 100) = [LEAN.0, LEAN.1] => {
            label: "Palm lean", unit: "%",
            help: "The least and the most Randomize's coconut and date palms lean, as their Bend: 0% is upright and 100% leans like a palm over a beach, some 40 degrees. Palms on a slope or by water lean the more within it. Used on the next press.",
            mcp: "the least and the most randomize_lawn's palms lean, as their `bend`: 0 upright, 100 a coconut palm leaning some 40 degrees from its foot to its crown; those on a slope or by water lean the more within it",
        }
        /// Randomize: the least and the most its trees' ivy has grown, as
        /// the Plant's Ivy growth, by each tree's age.
        ivy: range(0, 100) = [IVY.0, IVY.1] => {
            label: "Ivy growth", unit: "%",
            help: "The least and the most the ivy on Randomize's oaks, beeches, birches and Scots pines has grown, as their Ivy growth: young trees near the least, old ones near the most. Which trees have ivy is Randomize's. Used on the next press.",
            mcp: "the least and the most the ivy randomize_lawn grows on its trees has grown, as each plant's ivy growth (`growth`): young trees near the least, old ones near the most",
        }
        /// Randomize: the least and the most long its kapoks' vines are, as
        /// the Plant's Vine length, by each tree's age.
        vines: range(0, 100) = [VINES.0, VINES.1] => {
            label: "Vine length", unit: "%",
            help: "The least and the most long the vines on Randomize's kapoks are, as their Vine length: young trees near the least, old ones near the most. Used on the next press.",
            mcp: "the least and the most long the vines randomize_lawn grows on its kapoks are, as each plant's vine length (`growth`): young trees near the least, old ones near the most",
        }
    }
}
