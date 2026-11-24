//! Patterns laid on a form in place of plain brick: stepping stones, and
//! the tile patterns (medallions, a rug, planks, bricks and cobblestone).
//!
//! A flat form is fitted as one outline (see `fit_planar`). Stepping stones
//! cut the same region into many small outlines first and fit each as its
//! own ([`lay_stones`]), so every stone has the sloped, continuous edges a
//! flat form has, and the stones follow whatever region the form gives
//! them: the band along a curved path, a ring, a disc, a filled outline.
//!
//! A tile pattern does not reshape the form. The region is fitted as the
//! one outline it is, and the pattern then colours that fit a cell at a
//! time ([`lay_mosaic`], [`lay_tiles`]). The same tiles are laid on the
//! flat faces of a form that is not flat all over and on the sides of a
//! box ([`lay_mosaic_on`], called from `spec::pattern_flat_faces` and
//! `spec::pattern_side_faces`, in `spec/faces.rs`). Each style is drawn by a rule of its own
//! (see [`Drawn`]).
//!
//! ## Stepping stones
//!
//! The stones are the cells of a Voronoi diagram: points are scattered over
//! the region, and each stone is the ground nearer its point than any
//! other, drawn in from its neighbours by half the gap between stones and
//! with its corners rounded off.
//! https://en.wikipedia.org/wiki/Voronoi_diagram
//!
//! The patterns were asked for under the name of wave function collapse,
//! which fills a grid with tiles that agree with their neighbours:
//! https://github.com/mxgmn/WaveFunctionCollapse
//! That suits a pattern made only of small repeated motifs. The tile
//! patterns were first made with it and are now drawn by rule (see
//! [`Style`]). It does not suit stones. Its rules are local, a few
//! cells across, and nothing local says how large a stone has grown: the
//! tiles that make a stone's inside can be laid for ever. Its output is
//! also the grid's own squares, where a stone wants an outline at any
//! angle. Scattered points give stones of a chosen size by construction,
//! and their outlines are exact curves for the outline fitter to follow.
//! The same author's MarkovJunior grows its own regions from scattered
//! points for the same reason: https://github.com/mxgmn/MarkovJunior
//!
//! The points are scattered by throwing darts: a point is kept if it is no
//! nearer than a least distance to any point already kept ("Poisson disc"
//! sampling), which spreads them evenly without a grid showing through.
//! https://en.wikipedia.org/wiki/Supersampling#Poisson_disk
//! They come from a small generator of numbers started from the form's
//! seed, so one seed is always one path of stones, on every machine.

use crate::fit_planar::{fit_planar, Fit, Opts};
use crate::par::Threads;
use crate::shapes::{CellBrick, Special};
use glam::{DVec2, DVec3};
use std::collections::HashMap;

mod settings;
pub use settings::{Mosaic, MosaicTable, STYLE_WORDS};
// The stepping stones, the patterns drawn by rule, and the medallions
// and the rug, a file each.
mod stones;
pub use stones::*;
mod drawn;
use drawn::*;
mod laid;
use laid::*;
mod wrapped;
pub use wrapped::wrap_box;
mod figured;
use figured::*;

/// A style of mosaic: a pattern drawn by rule (see [`drawn`]).
///
/// Styles were first small samples whose motifs wave function collapse
/// strewed over the floor. Those floors were even and aimless beside the
/// drawn ones, which have a middle and are their own mirror image, and
/// the sampled styles and the solver were taken out.
pub struct Style {
    pub name: &'static str,
    drawn: Drawn,
}

/// The styles on offer.
pub const STYLES: [Style; 5] = [
    Style { name: "medallions", drawn: Drawn::Medallions },
    Style { name: "rug", drawn: Drawn::Rug },
    Style { name: "planks", drawn: Drawn::Planks },
    Style { name: "bricks", drawn: Drawn::Bricks },
    Style { name: "cobblestone", drawn: Drawn::Cobbles },
];

/// Take bricks off a curved form, and say why, in the three parts the
/// user asked of a note (2026-11-19 and 2026-11-23): the issue, what it
/// means, and the control and value to set. `None` where nothing was set.
///
/// The user, 2026-11-24: "'bevelled' only makes sense for flat surfaces.
/// Bricks should NOT be offered for curved forms like the Pyramid,
/// Revolve, or Sphere." Bricks are courses laid on a flat face; on such a
/// form a pattern is laid only on whatever few columns happen to be flat
/// all through (see `spec::pattern_flat_faces`), which shows as a patch
/// of courses on a curve. The Texture list leaves bricks out for those
/// forms (a sphere's offers glass alone; a pyramid, a turned form and an
/// imported model have no list), and for a band built as a round tube. A
/// form can still come by them: a form changed in the panel keeps the
/// texture it had, and MCP or a save may ask for them; then they are taken
/// off here. The other styles are left as they are: the user named bricks.
pub fn settle(spec: &mut crate::spec::Spec) -> Option<String> {
    use crate::spec::Form;
    let mosaic = spec.mosaic?;
    if STYLES.get(mosaic.style).map(|s| s.name) != Some("bricks") {
        return None;
    }
    let (why, then) = match spec.form {
        Form::Sphere => ("a sphere is curved all over", "Change the form to Cube, Circle, Spline or Arch, then set Texture to bricks"),
        Form::Pyramid => ("a pyramid's sides slope", "Change the form to Cube, Circle, Spline or Arch, then set Texture to bricks"),
        Form::Revolve => ("a turned form is curved all round", "Change the form to Cube, Circle, Spline or Arch, then set Texture to bricks"),
        Form::Imported => ("an imported model's faces are curved or sloped", "Change the form to Cube, Circle, Spline or Arch, then set Texture to bricks"),
        Form::Arc | Form::Circle | Form::Arch(_) | Form::Spline | Form::Bezier if spec.tube => ("a round tube is curved all round", "Untick Round tube, then set Texture to bricks"),
        _ => return None,
    };
    spec.mosaic = None;
    Some(format!("Bricks are laid in courses on a flat face, and {why}, so it is built without them: Texture is set to none. {then}."))
}

/// A tile of a mosaic, as the colour at each of its four corners: top
/// left, top right, bottom left, bottom right, with the rows of tiles
/// running the way y does. A tile of one colour has it at all four. A tile cut
/// along a diagonal into two triangles has one colour at one end of the
/// other diagonal and the second at its other end; the two corners the cut
/// runs through belong to neither, and are [`ON_CUT`].
///
/// Told by its corners, a tile is turned by moving its corners round,
/// which is all a quarter turn or a mirror image does to it.
type Tile = [u8; 4];
const ON_CUT: u8 = 255;

/// Which of `count` colours a brick takes whose pattern gives it the
/// number `shade` (see `spec::Built::shades`).
///
/// A pattern numbers its parts and not its colours: 0 is the ground and
/// each number above it one feature of the pattern (a rug's frame, its
/// medallion, the stems of its field). The ground has the first colour to
/// itself. The features share the rest out in turn, going round again when
/// there are more features than colours. So two colours give the whole
/// pattern in one colour on the other, and every colour added picks one
/// more feature out, until each has its own.
///
/// Going round all the colours, the ground's among them, was the first
/// rule, and it painted some feature the colour of the ground whenever
/// there were fewer colours than features: that feature vanished.
pub fn colour_of(shade: u8, count: usize) -> usize {
    match (shade, count) {
        (0, _) | (_, 0 | 1) => 0,
        _ => 1 + (shade as usize - 1) % (count - 1),
    }
}

/// The styles that are drawn by rule and not learnt from a sample.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Drawn {
    /// a rug in the Persian manner: borders, a layered medallion at the
    /// middle, a corner piece in each corner, and scrolling stems with
    /// flowers over the field (see [`rug_garden`])
    Rug,
    /// a few figures repeated over the floor like a tiled ceiling, each
    /// repeat its own mirror image eight ways
    Medallions,
    /// a floor of boards (see [`planks`])
    Planks,
    /// bricks in courses, every one a rectangle (see [`Masonry`])
    Bricks,
    /// stones of any shape fitted together (see [`Masonry`])
    Cobbles,
}

/// How many tiles of a pattern are worth a thread of their own to draw
/// (see `par::Threads::map_ranges`): a tile of cobblestone takes 3 to 5
/// microseconds, since each of the four or five places it is asked at looks
/// through fifteen stones twice; a tile of bricks 0.3, a brick being found
/// from its course and joint by arithmetic; a tile of a rug or of
/// medallions about 0.4, the distance to a few dozen figures.
const COBBLE_TILES_A_THREAD: usize = 128;
const BRICK_TILES_A_THREAD: usize = 1_600;
const FIGURED_TILES_A_THREAD: usize = 1_280;

/// How many cells of bricks are worth a thread of their own when their
/// bevelled tops are shaped: 0.2 to 0.4 microseconds a cell, its brick
/// asked at the cell's eight corners. That is 2 to 6 milliseconds for a
/// floor 140 cells across: little, but a third of what is left of such a
/// floor's build once its outline is sampled on several threads.
const BEVELLED_CELLS_A_THREAD: usize = 1_600;

/// How many places a region is asked about are worth a thread of their
/// own: the figure `fit_planar` has for lattice points, the same question
/// asked as far from the region's edge.
const PLACES_A_THREAD: usize = 4_000;

/// Colour a fitted region as a mosaic and push it through cells
/// `w0..w0 + depth` across `axis`, onto `bricks`, with each brick's number
/// (0 to 7) onto `shades`. Returns `fit` as it was given.
///
/// `fit` is the region already fitted as the one solid it is (by
/// [`lay_mosaic`]), so that its edge is as smooth as any flat form's, or a
/// set of whole cells taken as they stand (by [`lay_mosaic_on`]). Here it
/// is only coloured. It is cut into tiles of one cell on the brick grid,
/// and the style's rule gives each tile its colours (see [`drawn`]): one
/// colour, or two triangles of two colours either side of a diagonal.
///
/// A tile cut into triangles is two sloped bricks of one cell each. The
/// two fill one box between them, as the two halves of a sloped pair do
/// anywhere else. Everything else the fit made whole is whole cells, and
/// those are sorted by their tile's colour and joined again into bricks
/// of one colour, so that tiles of a colour side by side are one brick
/// and not a brick each.
///
/// The fit's own sloped bricks, along a slanting edge, stay where they
/// are. One whose two sides share a divisor is taken apart into smaller
/// ones of the same slope over whole cells, and each that remains takes
/// the pattern's colour at the middle of its solid half.
///
/// Bevelled bricks, in a form two or more cells deep, have their top cell
/// laid apart from the rest: a sloped brick along each side of a brick of
/// the wall, a hipped one at each corner and a block between. Those are
/// found a cell at a time and joined into long pieces by [`joined`].
///
/// The colours were first fitted one at a time, each colour's tiles as a
/// solid of its own. The outline fitter is made to prefer a slope to a
/// staircase, and so it turned the stepped edge between two colours of
/// small tiles into a slope, on both sides: bricks of two colours in one
/// place. Sorting whole cells cannot do that.
///
/// A tile is plain ground, the style's first colour, wherever it is not
/// whole: where the edge of the region or one of the edge's sloped bricks
/// cuts into it, since a brick is one colour. So are the tiles within
/// `border` of the edge. A floor mosaic has a border, and it keeps the
/// pattern clear of the part of the floor the edge has cut up.
#[allow(clippy::too_many_arguments)]
fn lay_tiles(fit: Fit, region: &(dyn Fn(DVec2) -> f64 + Sync), settings: &Mosaic, axis: usize, min: [i32; 2], max: [i32; 2], w0: i32, depth: i32, opts: &Opts, bricks: &mut Vec<CellBrick>, shades: &mut Vec<u8>) -> Fit {
    let (ua, va) = match axis {
        0 => (1, 2),
        1 => (0, 2),
        _ => (0, 1),
    };
    // A tile is one cell. It could once be set larger, and wider than
    // deep, and that did nothing a player wanted: it drew the same
    // pattern coarser, or stretched. (The sums below still carry a
    // tile's two sizes, for a pattern of larger tiles to be had again by
    // changing this one line.)
    let (wide, tall): (i32, i32) = (1, 1);
    let style = &STYLES[settings.style.min(STYLES.len() - 1)];
    // the tiles that cover the box, set on multiples of a tile's size so
    // that moving the form does not slide the pattern under it
    // A style that is its own mirror image has its tiles set out from the
    // middle of the floor instead. Set on multiples of a tile's size, a
    // floor that did not happen to lie evenly on them had a part row of
    // tiles down one side and none down the other, and the pattern sat
    // to one side of the floor.
    let mirrored = matches!(style.drawn, Drawn::Rug | Drawn::Medallions);
    let from = if mirrored { [(min[0] + max[0]).div_euclid(2), (min[1] + max[1]).div_euclid(2)] } else { [0, 0] };
    let first = [(min[0] - from[0]).div_euclid(wide), (min[1] - from[1]).div_euclid(tall)];
    let across = ((max[0] - from[0] + wide - 1).div_euclid(wide) - first[0]).max(1) as usize;
    let down = ((max[1] - from[1] + tall - 1).div_euclid(tall) - first[1]).max(1) as usize;
    let tile_of = |x: i32, y: i32| ((y - from[1]).div_euclid(tall) - first[1]) as usize * across + ((x - from[0]).div_euclid(wide) - first[0]) as usize;
    let middle = |k: usize| DVec2::new(from[0] as f64 + ((first[0] + (k % across) as i32) as f64 + 0.5) * wide as f64, from[1] as f64 + ((first[1] + (k / across) as i32) as f64 + 0.5) * tall as f64);
    // how deep inside the region a tile's middle is, in tiles (by its shorter side): under nothing, it is outside
    let inside: Vec<f64> = opts.threads.map(across * down, PLACES_A_THREAD, |k| -region(middle(k)) / wide.min(tall) as f64);
    let cells = |piece: &crate::fit_planar::Piece| {
        let (x, y, w, h) = (piece.x, piece.y, piece.w, piece.h);
        (0..w * h).map(move |k| (x + k % w, y + k / w))
    };
    // The fit's pieces, with each long sloped one taken apart. A sloped
    // brick is one colour, and along a slanting edge the fit lays sloped
    // bricks many cells long, which showed as plain triangles standing in
    // the pattern all down the edge. A triangle whose two sides share a
    // divisor is that many smaller triangles of the same slope along its
    // sloped side, over a staircase of whole cells, and the whole cells
    // take the pattern like any others. (A triangle of 8 by 4 is four of
    // 2 by 1; one of 7 by 3 has no smaller and stays as it is.) The
    // surface is the same either way: the small triangles' sloped sides
    // are the large one's, end to end.
    let mut pieces: Vec<crate::fit_planar::Piece> = Vec::new();
    for piece in &fit.pieces {
        let steps = {
            let (mut a, mut b) = (piece.w, piece.h);
            while b != 0 {
                (a, b) = (b, a % b);
            }
            a.max(1)
        };
        if piece.mask == 15 || steps == 1 {
            pieces.push(*piece);
            continue;
        }
        let missing = (!piece.mask & 15).trailing_zeros() as i32;
        let (w, h) = (piece.w / steps, piece.h / steps);
        for j in 0..steps {
            for i in 0..steps {
                // how many steps towards the corner the triangle lacks, each way
                let towards = (if missing & 1 == 1 { i } else { steps - 1 - i }) + (if missing & 2 == 2 { j } else { steps - 1 - j });
                if towards < steps {
                    pieces.push(crate::fit_planar::Piece { mask: if towards == steps - 1 { piece.mask } else { 15 }, x: piece.x + i * w, y: piece.y + j * h, w, h });
                }
            }
        }
    }
    // how many of each tile's cells the fit made whole: a tile short of
    // any, or within the border, is plain
    let mut whole_cells = vec![0; across * down];
    for piece in pieces.iter().filter(|piece| piece.mask == 15) {
        for (x, y) in cells(piece) {
            whole_cells[tile_of(x, y)] += 1;
        }
    }
    let unbroken: Vec<bool> = whole_cells.iter().map(|n| *n == wide * tall).collect();
    let edge = settings.border.clamp(0, 8) as f64 - 0.5;
    let plain: Vec<bool> = (0..across * down).map(|k| !unbroken[k] || inside[k] < edge).collect();
    // A wall of bevelled bricks: the top cell of every brick is laid
    // further down, sloping to the brick's edge, and everything else
    // stops a cell short of the wall's face. (A wall one cell deep has no
    // room for it.)
    let wall = (style.drawn == Drawn::Bricks && settings.bevel && !settings.sunk && depth >= 2).then(|| Masonry::new(settings, false, [across, down]));
    // The depth the other two styles have. Planks: the last row of tiles
    // of every row of boards is one long ramp down to the next row, so
    // that each row stands a cell proud of the one beside it along a
    // straight shadow line, as lapped boards do. (It needs boards three
    // tiles broad or more. A board two tiles broad is then half ramp, and
    // a floor of them looked ribbed like corrugated iron, not boarded:
    // at the usual size, 2, there are no grooves.) Cobblestone and bricks
    // with their mortar sunk: the mortar's tiles have no top cell, so the
    // stones or bricks stand a cell proud of it, flat, with upright sides.
    // (It needs mortar to sink.)
    //
    // Both are whole cells and ramps as long as a row, which is what a
    // bevel had to be cut down to before it looked clean (see
    // [`Masonry`]). Cobbles domed, or bevelled like bricks, were not
    // brought back: a cobble's sides are at any angle, and a slope along
    // them is a spray of single wedges. A groove of two ramps facing each
    // other between boards was tried and takes a board two tiles broad
    // down to a ridge with no level top.
    let grooved = style.drawn == Drawn::Planks && settings.bevel && depth >= 2 && settings.size >= 3;
    let sunk = matches!(style.drawn, Drawn::Cobbles | Drawn::Bricks) && settings.sunk && depth >= 2 && settings.mortar;
    let low = depth - (wall.is_some() || grooved || sunk) as i32;
    let plain_colour = 0;
    let mut tiles = drawn(style.drawn, [across, down], &unbroken, settings, opts.threads);
    // (the pattern as it was drawn, for the sloped bricks of the edge to be coloured by)
    let pattern = tiles.clone();
    for k in (0..across * down).filter(|k| plain[*k]) {
        tiles[k] = [plain_colour; 4];
    }
    let mut push = |mask4: u8, x: i32, y: i32, w: i32, h: i32, shade: u8| {
        let mask = (0..8u8).fold(0u8, |m, c| m | (mask4 >> ((c >> ua & 1) | (c >> va & 1) << 1) & 1) << c);
        let mut at = 0;
        while at < low {
            let run = (low - at).min(opts.max_ext.max(1));
            let (mut min, mut ext) = ([0; 3], [0; 3]);
            (min[ua], min[va], min[axis]) = (x, y, w0 + at);
            (ext[ua], ext[va], ext[axis]) = (w, h, run);
            bricks.push(CellBrick { special: Special::NONE, mask, min, ext });
            shades.push(shade);
            at += run;
        }
    };
    // the tiles cut into two triangles: a sloped brick each, a tile in size
    // (a piece's mask has a bit for each corner it fills: 1 top left, 2 top
    // right, 4 bottom left, 8 bottom right, rows running the way y does)
    // (the top cell of whatever has one laid apart from the rest: see the bevelled tops and the grooves, below)
    let mut tops: Vec<(CellBrick, u8)> = Vec::new();
    for (k, tile) in tiles.iter().enumerate().filter(|(_, tile)| tile.contains(&ON_CUT)) {
        let (x, y) = (from[0] + (first[0] + (k % across) as i32) * wide, from[1] + (first[1] + (k / across) as i32) * tall);
        // cut from bottom left to top right, or from top left to bottom right
        let halves = if tile[1] == ON_CUT { [(0b0111, tile[0]), (0b1110, tile[3])] } else { [(0b1101, tile[2]), (0b1011, tile[1])] };
        for (mask4, shade) in halves {
            push(mask4, x, y, wide, tall, shade);
            // (sunk mortar: the half of the tile that is stone keeps its top cell, the same half tile one cell deep)
            if sunk && shade != 0 {
                let mask = (0..8u8).fold(0u8, |m, c| m | (mask4 >> ((c >> ua & 1) | (c >> va & 1) << 1) & 1) << c);
                let (mut min, mut ext) = ([0; 3], [1; 3]);
                (min[ua], min[va], min[axis]) = (x, y, w0 + low);
                (ext[ua], ext[va]) = (wide, tall);
                tops.push((CellBrick { special: Special::NONE, mask, min, ext }, shade));
            }
        }
    }
    // the whole cells of every other tile, each with its tile's colour
    let mut whole: Vec<(i32, i32, u8)> = Vec::new();
    for piece in &pieces {
        if piece.mask == 15 {
            whole.extend(cells(piece).filter(|(x, y)| !tiles[tile_of(*x, *y)].contains(&ON_CUT)).map(|(x, y)| (y, x, tiles[tile_of(x, y)][0])));
        } else {
            // A sloped brick of the edge: the colour the pattern has
            // where the middle of its solid half lies, a third of the
            // way in from its square corner, unless that is within the
            // border. Left plain, the edge of a mosaic with no border
            // was a row of bare triangles.
            let missing = (!piece.mask & 15).trailing_zeros();
            let (x, y) = (piece.x as f64 + piece.w as f64 * if missing & 1 == 1 { 1.0 / 3.0 } else { 2.0 / 3.0 }, piece.y as f64 + piece.h as f64 * if missing & 2 == 2 { 1.0 / 3.0 } else { 2.0 / 3.0 });
            let k = tile_of(x.floor() as i32, y.floor() as i32);
            // (how far across its tile the place is, and how far down, each from 0 to 1)
            let (across_tile, down_tile) = (((x - from[0] as f64) / wide as f64).rem_euclid(1.0), ((y - from[1] as f64) / tall as f64).rem_euclid(1.0));
            let colour = match pattern[k] {
                _ if inside[k] < edge => plain_colour,
                // (of a tile cut in two, the half the place is in)
                [a, ON_CUT, ON_CUT, b] => if across_tile + down_tile < 1.0 { a } else { b },
                [ON_CUT, a, b, ON_CUT] => if across_tile > down_tile { a } else { b },
                [colour, ..] => colour,
            };
            push(piece.mask, piece.x, piece.y, piece.w, piece.h, colour);
        }
    }
    // Joined into bricks of one colour: along each row into runs, and a run
    // onto the brick above it where that is the same run of the same
    // colour. (The largest rectangles would be fewer bricks still, and are
    // a harder problem than a floor's worth of bricks is worth.)
    whole.sort();
    // The bevelled tops. For each cell of a brick the brick is asked at
    // the cell's eight corners whether it reaches that high there: at its
    // outline it stands a cell short of the wall's face, and a cell in it
    // is whole. The corners it reaches are a shape: all eight a whole
    // cell, the four below and two above a sloped brick, the four below
    // and one above the hipped brick of a corner. (This is how the fitter
    // of solid forms chooses a cell's brick, see `fit_volume`, done here
    // by hand for one layer, a wall being hundreds of small solids and
    // that fitter being made for one large one.) They are laid a cell at
    // a time and then joined, so that a brick's top is nine bricks: a
    // sloped one the length of each side, four corners and a block.
    if let Some(wall) = &wall {
        // (a cell's place in the pattern: tiles are counted from the first, and a tile is a cell)
        let place = |x: f64, y: f64| DVec2::new(x - (from[0] + first[0] * wide) as f64, y - (from[1] + first[1] * tall) as f64);
        // Each cell's shape is found on `opts.threads`, a cell's being its
        // own affair, and the bricks are put down after, in the cells' order.
        let shaped: Vec<Option<u8>> = opts.threads.map(whole.len(), BEVELLED_CELLS_A_THREAD, |k| {
            let (y, x, colour) = whole[k];
            if colour == 0 {
                return None;
            }
            let piece = wall.piece(place(x as f64 + 0.5, y as f64 + 0.5));
            let reaches = |dx: f64, dy: f64, up: f64| wall.inside(piece, place(x as f64 + dx, y as f64 + dy)) >= up - 1e-6;
            // (a corner is bit `across | down << 1 | up << 2`, here across the wall, down it, and out of it; then as the wall stands)
            let corners = (0..8u8).fold(0u8, |mask, c| mask | (reaches((c & 1) as f64, (c >> 1 & 1) as f64, (c >> 2) as f64) as u8) << c);
            let mask = (0..8u8).fold(0u8, |m, c| m | (corners >> ((c >> ua & 1) | (c >> va & 1) << 1 | (c >> axis & 1) << 2) & 1) << c);
            crate::shapes::shape_info(mask).is_some().then_some(mask)
        });
        for (&(y, x, colour), mask) in whole.iter().zip(shaped) {
            let Some(mask) = mask else { continue };
            let (mut min, mut ext) = ([0; 3], [1; 3]);
            (min[ua], min[va], min[axis]) = (x, y, w0 + low);
            ext[axis] = 1;
            tops.push((CellBrick { special: Special::NONE, mask, min, ext }, colour));
        }
    }
    if grooved || sunk {
        let broad = settings.size.clamp(1, 16);
        for &(y, x, colour) in &whole {
            // (a corner is bit `across | down << 1 | up << 2`, as for the bevelled tops)
            let corners: u8 = if sunk {
                if colour == 0 {
                    continue;
                }
                crate::shapes::CUBE
            } else if ((y - from[1]).div_euclid(tall) - first[1]).rem_euclid(broad) == broad - 1 {
                // the four below, and above them the two on the side of the row's own boards
                0b0011_1111
            } else {
                crate::shapes::CUBE
            };
            let mask = (0..8u8).fold(0u8, |m, c| m | (corners >> ((c >> ua & 1) | (c >> va & 1) << 1 | (c >> axis & 1) << 2) & 1) << c);
            let (mut min, mut ext) = ([0; 3], [1; 3]);
            (min[ua], min[va], min[axis]) = (x, y, w0 + low);
            ext[axis] = 1;
            tops.push((CellBrick { special: Special::NONE, mask, min, ext }, colour));
        }
    }
    let limit = opts.max_ext.max(1);
    let mut open: Vec<(i32, i32, i32, i32, u8)> = Vec::new(); // x, y, w, h, colour: bricks that end on the row above
    let mut at = 0;
    while at < whole.len() {
        let row = whole[at].0;
        let mut runs: Vec<(i32, i32, u8)> = Vec::new(); // x, w, colour
        while at < whole.len() && whole[at].0 == row {
            let (_, x, colour) = whole[at];
            match runs.last_mut() {
                Some(run) if run.0 + run.1 == x && run.2 == colour && run.1 < limit => run.1 += 1,
                _ => runs.push((x, 1, colour)),
            }
            at += 1;
        }
        let mut still = Vec::new();
        for (x, w, colour) in runs {
            match open.iter().position(|b| b.0 == x && b.2 == w && b.4 == colour && b.1 + b.3 == row && b.3 < limit) {
                Some(above) => {
                    let mut brick = open.swap_remove(above);
                    brick.3 += 1;
                    still.push(brick);
                }
                None => still.push((x, row, w, 1, colour)),
            }
        }
        // a brick nothing was joined to this row is finished
        for (x, y, w, h, colour) in open.drain(..) {
            push(15, x, y, w, h, colour);
        }
        open = still;
    }
    for (x, y, w, h, colour) in open {
        push(15, x, y, w, h, colour);
    }
    for (brick, colour) in joined(tops, opts.max_ext.max(1)) {
        bricks.push(brick);
        shades.push(colour);
    }
    fit
}

/// Bricks laid a cell at a time, joined into the longest bricks that fill
/// the same room: cells into rows, rows into slabs and slabs into blocks.
///
/// Two bricks join if they are the same shape and colour, lie end to end
/// along an axis with the same extent across it, and the shape is the
/// same all the way along that axis: a sloped brick may be lengthened
/// along its ridge and not across its slope, which would change the
/// slope. Each axis is taken in turn. A brick that is one of the game's
/// pieces (a studded plate, a ramp, a round brick: `special`) is never
/// joined, to another or to a plain brick: its corners alone do not say
/// what it is, and a studded plate joined to a plain cube of its colour
/// would have gained or lost its studs.
pub fn joined(bricks: Vec<(CellBrick, u8)>, limit: i32) -> Vec<(CellBrick, u8)> {
    let mut bricks = bricks;
    for along in 0..3 {
        // whether a shape is the same at both ends of this axis: every corner filled or not as the corner opposite it along the axis is
        let even = |mask: u8| (0..8u8).all(|c| mask >> c & 1 == mask >> (c ^ 1 << along) & 1);
        let (a, b) = match along {
            0 => (1, 2),
            1 => (0, 2),
            _ => (0, 1),
        };
        // (those that may join are side by side once sorted so: alike in all but where they start along the axis)
        bricks.sort_by_key(|(brick, colour)| (brick.special, brick.mask, *colour, brick.min[a], brick.min[b], brick.ext[a], brick.ext[b], brick.min[along]));
        let mut out: Vec<(CellBrick, u8)> = Vec::with_capacity(bricks.len());
        for (brick, colour) in bricks {
            match out.last_mut() {
                Some((last, shade)) if *shade == colour && last.mask == brick.mask && brick.special.is_none() && last.special.is_none() && even(brick.mask) && last.min[a] == brick.min[a] && last.min[b] == brick.min[b] && last.ext[a] == brick.ext[a] && last.ext[b] == brick.ext[b] && last.min[along] + last.ext[along] == brick.min[along] && last.ext[along] + brick.ext[along] <= limit => last.ext[along] += brick.ext[along],
                _ => out.push((brick, colour)),
            }
        }
        bricks = out;
    }
    // (in the order they stand, so that one wall is always the same list of bricks)
    bricks.sort_by_key(|(brick, _)| (brick.min[2], brick.min[1], brick.min[0], brick.mask));
    bricks
}

/// Fit a mosaic over a region (a flat band, a filled outline) and push it
/// through cells `w0..w0 + depth` across `axis`: see [`lay_tiles`], which
/// colours the fit this makes.
#[allow(clippy::too_many_arguments)]
pub fn lay_mosaic(region: &(dyn Fn(DVec2) -> f64 + Sync), settings: &Mosaic, axis: usize, min: [i32; 2], max: [i32; 2], w0: i32, depth: i32, opts: &Opts, bricks: &mut Vec<CellBrick>, shades: &mut Vec<u8>) -> Fit {
    // The floor is fitted exactly as it is with no pattern: a pattern
    // colours a form and does not reshape it. Along a slanting edge that
    // fit lays sloped bricks many cells long, and each is one colour, the
    // pattern's colour at its middle. For a while the floor was fitted
    // with no brick longer than five cells, so that the edge's bricks
    // were small enough to carry the pattern; but a slant drawn in short
    // bricks follows the form less closely (1.5% of a curving band amiss
    // against 0.6%), and a form that changed its outline when a pattern
    // was chosen was the worse fault.
    let fit = fit_planar(&|x, y| region(DVec2::new(x, y)), min, max, opts);
    lay_tiles(fit, region, settings, axis, min, max, w0, depth, opts, bricks, shades)
}

/// Lay a mosaic on a given set of whole cells and push it through cells
/// `w0..w0 + depth` across `axis`: the flat part of a form that is not
/// flat all over (see `spec::pattern_flat_faces`). Nothing is fitted: the
/// cells are the floor as they stand, with no sloped edge of their own,
/// since what lies round them is the rest of the form's bricks.
pub fn lay_mosaic_on(cells: &[(i32, i32)], settings: &Mosaic, axis: usize, w0: i32, depth: i32, opts: &Opts, bricks: &mut Vec<CellBrick>, shades: &mut Vec<u8>) {
    let Some(first) = cells.first() else { return };
    let (min, max) = cells.iter().fold(([first.0, first.1], [first.0 + 1, first.1 + 1]), |(min, max), (x, y)| ([min[0].min(*x), min[1].min(*y)], [max[0].max(x + 1), max[1].max(y + 1)]));
    let within: std::collections::HashSet<(i32, i32)> = cells.iter().copied().collect();
    let fit = Fit { pieces: cells.iter().map(|(x, y)| crate::fit_planar::Piece { mask: 15, x: *x, y: *y, w: 1, h: 1 }).collect(), solid: cells.len() as f64, error: 0.0 };
    // (how deep inside the floor a place is, for the plain border: a cell of the set is taken as far inside, there being no outline to measure from)
    let region = |p: DVec2| if within.contains(&(p.x.floor() as i32, p.y.floor() as i32)) { -1.0e6 } else { 1.0 };
    lay_tiles(fit, &region, settings, axis, min, max, w0, depth, opts, bricks, shades);
}

/// Which separate piece of a flat build each brick belongs to: bricks that
/// touch are one piece, and each stone of a path is a piece of its own.
/// Returns a number for each brick, the same for bricks of one piece.
///
/// The pieces are found from the bricks alone, with no memory of the stones
/// they were laid as, so that a build can be flipped, turned, scaled or
/// read back from a file and still be told apart into its stones. Whether
/// two bricks touch is asked of their solid parts and not of their boxes:
/// across a narrow gap, the empty half of one stone's sloped brick shares
/// cells with its neighbour's. So each brick is sampled, four samples to a
/// cell each way, seen along the axis the build is pushed through, and
/// samples side by side are one piece.
///
/// A build that is not flat (some brick is not the same all the way
/// through along any one axis) is one piece.
pub fn pieces(bricks: &[CellBrick]) -> Vec<u32> {
    const FINE: i32 = 4;
    // the axis every brick is a prism along: its corners at one end match those at the other
    let through = (0..3).find(|axis| bricks.iter().all(|b| (0..8u8).filter(|c| c >> axis & 1 == 0).all(|c| (b.mask >> c & 1) == (b.mask >> (c | 1 << axis) & 1))));
    let Some(axis) = through else { return vec![0; bricks.len()] };
    let (ua, va) = match axis {
        0 => (1, 2),
        1 => (0, 2),
        _ => (0, 1),
    };
    // each sample that some brick's solid part covers, and one brick that covers it
    let mut held: HashMap<(i32, i32), usize> = HashMap::new();
    for (n, b) in bricks.iter().enumerate() {
        let Some(info) = crate::shapes::shape_info(b.mask) else { continue };
        for j in 0..b.ext[va] * FINE {
            for i in 0..b.ext[ua] * FINE {
                let mut at = [0.5; 3];
                (at[ua], at[va]) = ((i as f64 + 0.5) / (b.ext[ua] * FINE) as f64, (j as f64 + 0.5) / (b.ext[va] * FINE) as f64);
                if crate::shapes::inside_shape(info, at[0], at[1], at[2]) {
                    held.insert((b.min[ua] * FINE + i, b.min[va] * FINE + j), n);
                }
            }
        }
    }
    // spread a piece's number from sample to sample
    let mut piece_of_sample: HashMap<(i32, i32), u32> = HashMap::new();
    let mut piece_of_brick: Vec<Option<u32>> = vec![None; bricks.len()];
    let mut next = 0;
    let mut starts: Vec<(i32, i32)> = held.keys().copied().collect();
    starts.sort();
    for start in starts {
        if piece_of_sample.contains_key(&start) {
            continue;
        }
        let mut open = vec![start];
        while let Some(at) = open.pop() {
            let Some(brick) = held.get(&at) else { continue };
            if piece_of_sample.insert(at, next).is_some() {
                continue;
            }
            piece_of_brick[*brick].get_or_insert(next);
            open.extend([(at.0 + 1, at.1), (at.0 - 1, at.1), (at.0, at.1 + 1), (at.0, at.1 - 1)]);
        }
        next += 1;
    }
    piece_of_brick.into_iter().map(|piece| piece.unwrap_or(0)).collect()
}

#[cfg(test)]
mod tests;
