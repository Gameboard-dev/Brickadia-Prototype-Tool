//! Glass: a form glazed as panes of the game's glass held in a frame,
//! plain, or stained in pieces of many colours with lead round each (see
//! [`stained`]).
//!
//! Five forms take it, each in the way its own kind of building is
//! glazed:
//!
//! - a sphere, a dome or a segment of one is a geodesic dome: a frame of
//!   bars along the edges of its windows, which have from 3 to 8 corners
//!   (hexagons with twelve pentagons as it starts out; see [`tiling`]),
//!   fewer on a dome too small for that many;
//! - an arch is a greenhouse: ribs that follow the arch's curve, one at
//!   each end and more between, and purlins that run the arch's depth,
//!   one at each foot and more between;
//! - a box is a hollow glass box, solid or not: each of its six faces is
//!   a window grid of its own, a frame round its edge and bars across it
//!   both ways, with its panes set into the wall. With a solid floor it
//!   stands on a floor of frame. A box too thin to hold two walls with a
//!   gap between them is one window through its shortest length;
//! - a circle is a round window: a rim, rings, spokes between them and a
//!   boss at the middle, after the user's own round window;
//! - a spline lying flat in one plane is glazed as an arch is: its band a
//!   greenhouse, and its filled outline a window of that outline.
//!
//! In every form the frame is the form's whole wall, and the pane is a
//! thinner sheet at the middle of the wall, so the frame stands proud of
//! the glass on both faces, as a real glazing bar does. The user's own
//! greenhouse (`docs/plan/glass.md`) has the pane a microbrick thick in a
//! frame two to four deep.
//!
//! A bar is either a post or a rail, each with a width of its own, and the
//! panes have a width and a height: posts are the upright bars, so the
//! panes' width is the space between two posts, and rails are the bars
//! across, so their height is the space between two rails.
//!
//! Unlike the tile patterns of [`crate::pattern`], which colour a form's
//! bricks and leave it as it was fitted, glass decides which bricks there
//! are: a pane is thinner than the frame round it, so the bricks of the
//! plain form cannot be kept and coloured. Each cell of the form's box is
//! first told frame or glass by where its middle lies, and is then laid
//! against the frame's solid (the whole wall) or the glass's (the thin
//! sheet). The cells are then joined into bricks, frame with frame and
//! glass with glass, so that no brick is half glass. Telling the cells
//! apart first, and not building the frame and the glass as two separate
//! solids, keeps the two from overlapping: each cell belongs to one of
//! them.
//!
//! So the side of a bar, where frame meets glass, is a step of whole cells
//! on every form. Ramps and corner wedges along a bar's sides were tried,
//! and the user found they "complicate it" (2026-11-18).
//!
//! The form's own faces are laid in one of two ways ([`Faces`]). A sphere
//! or a dome is cubes alone: a cell is a whole cube where its middle is
//! inside its solid. Its curved faces were first fitted with
//! `fit_volume`'s 30 shapes, and the user found ramps and wedges there "not
//! justified": they result "in an uglier outline" and make the dome "more
//! asymmetrical" (2026-11-18). A cell decided by its middle alone has a
//! mirror image decided the same way, so the dome is the mirror image of
//! itself wherever its tiling is (the test
//! `a_symmetric_form_is_glazed_symmetrically`). An arch and a circle keep
//! their sloped faces, as the user asked on seeing them in cubes
//! ("Definitely", 2026-11-18): the curve of a greenhouse's roof and the
//! outline of a round window are fitted with the 30 shapes, as the user's
//! own `Windowed.brz` and `Circular Window.brz` are laid with wedges. A box
//! lies on the grid and is whole cubes either way. A form without glass is
//! fitted as it always was. A second way to lay the frame, as poles on
//! grids of their own at the bars' angles, is designed in
//! `docs/plan/glass.md`.
//!
//! A sphere, an arch or a circle glazed this way is laid cell by cell, and
//! not by the fitters that lay the plain form as long facets (`fit_round`,
//! `fit_planar`): a bar crosses such a facet at any angle, and a facet
//! cannot be half frame. Ramps are stretched over the gentle slopes of an
//! arch's and a circle's faces, as `fit_volume` stretches them.

use crate::fit_volume::{drop_spikes, merge, patterns, stretch_ramps, K};
use crate::par::Threads;
use crate::sdf::{Fill, Region, Stroke};
use crate::shapes::{least_unshared, CUBE};
use crate::spec::{plane_axes, Built, Form, Solid, Spec};
use glam::{DVec2, DVec3};
pub use stained::{Direction, Kind, Pattern, Subject, DIRECTIONS, KINDS, PATTERNS, PICTURE_FROM, SUBJECTS};

/// How a form is glazed: the settings a form carries for it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Glass {
    /// About how wide a pane is, in microbricks: the glass between two
    /// posts. Along a box's length and breadth, along an arch's depth,
    /// across a dome's panes, and round a circle's rings.
    pub width: i32,
    /// About how tall a pane is: the glass between two rails. Up a box's
    /// walls, along an arch's curve, and from one ring of a circle to the
    /// next. A dome's panes are as wide as they are tall, and take the
    /// width.
    pub height: i32,
    /// How wide an upright bar is, in microbricks: a box's posts, an
    /// arch's ribs, a dome's bars and a circle's spokes.
    pub post: i32,
    /// How wide a bar across is: a box's rails, an arch's purlins, the rim
    /// of a dome, and a circle's rings and rim.
    pub rail: i32,
    /// The most corners a dome's windows have, one of [`CORNERS`]: 3
    /// triangles, 5 pentagons, 6 hexagons (with twelve pentagons), 8
    /// octagons (with small squares between them). A dome too small for
    /// windows of so many corners has fewer (see [`tiling::corners_used`]).
    /// Other forms take no notice of it.
    pub corners: i32,
    /// How the frame is built (see [`Bars`]).
    pub bars: Bars,
    /// Whether a glass box's bottom face is solid frame, as a greenhouse
    /// stands on solid ground; `false` glazes all six faces. The user
    /// asked for "one independent glass inset for each face of the cube.
    /// Six in total" (2026-11-18), so it starts `false`. Other forms, and
    /// a box glazed as one window, take no notice of it.
    pub floor: bool,
    /// Plain or stained (see [`stained`]). The user asked for stained glass
    /// as a kind of the Glass texture, and not a texture of its own
    /// (2026-11-19), so it is a setting here and every glazed form takes
    /// it. The settings below are the stained kind's, and plain glass
    /// takes no notice of them.
    pub kind: Kind,
    /// What a stained face shows: a picture, coloured pieces, or one of
    /// the pictures chosen by the seed. A form or a face that cannot carry
    /// a picture has its pieces coloured (see [`settle`]).
    pub subject: Subject,
    /// About how large a piece of stained glass is, in microbricks: a
    /// quarry's side on a box, the spacing of a round window's rings and
    /// spokes, the width of a piece along a curve (which is
    /// [`stained::ALONG_CURVE`] times as long), and the size a picture's
    /// large parts, its sky or its ground, are cut into. One setting for
    /// all of these, since each is the same thing to the eye, the size of
    /// one piece of glass.
    pub piece: i32,
    /// How wide the lead is, in microbricks: round every piece of a
    /// picture, and the bars between coloured pieces. A setting of its own
    /// and not the plain kind's posts and rails, because lead runs in every
    /// direction round a piece and has no upright and across; and narrower
    /// than a bar by default, since lead is thin beside its glass.
    pub lead: i32,
    /// How many colours of the stained set coloured pieces are drawn from,
    /// the first that many (see [`stained::BLUE`]): 4 is the jewel set of
    /// cobalt, ruby, emerald and amber. A picture draws each of its parts in
    /// the colour of what it is, and takes no notice of it.
    pub colours: i32,
    /// How wide a picture's border is, in microbricks: a band of pieces
    /// round it, square on a box's face and cut by the angle on a round or
    /// arched one, as a medieval window has. 0 for none. Coloured pieces
    /// have none.
    pub border: i32,
    /// Which pattern of pieces or which picture: Another moves it on.
    pub seed: u64,
    /// How coloured pieces are laid out, random or in stripes (see
    /// [`Pattern`]). Where Any is asked, the form's own: stripes on a band,
    /// random pieces elsewhere (see [`pattern_used`]).
    pub pattern: Pattern,
    /// Which way stripes run (see [`Direction`]).
    pub direction: Direction,
}

/// How a glazed form's frame is built.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Bars {
    /// Of the form's own microbricks, on its own grid: every cell of the
    /// wall is frame or glass, so a bar at an angle to the grid is a
    /// staircase of whole cells. The only way built so far.
    Blocks,
    /// Of poles, each on a grid of its own turned to lie along its bar,
    /// with a microbrick at each joint where bars meet, and each pane on a
    /// grid in its own plane. Designed (`docs/plan/glass.md`) and not yet
    /// built: a form asking for it is built as [`Bars::Blocks`] until it is.
    Poles,
}

/// The save words of the ways a frame is built.
pub const BARS: [(Bars, &str); 2] = [(Bars::Blocks, "blocks"), (Bars::Poles, "poles")];

/// The numbers of corners a dome's windows may have, from fewest to most.
/// The user chose these four for the slider and asked for 4 and 7 to be
/// left out (2026-11-18): 4 was squares on a cube's grid, and 7, which no
/// tiling of a sphere has, was built as 6.
pub const CORNERS: [i32; 4] = [3, 5, 6, 8];

/// The least depth of a window glazed through its thickness, in
/// microbricks: a round window (a glazed circle), a box glazed as one
/// window, and each wall of a glass box. At this depth the pane is one
/// cell thick at the middle, and the frame stands a cell proud of it on
/// each face. At a depth of 1 or 2 the pane cannot be both thinner than
/// the frame and at its middle, and the user saw a round window whose pane
/// was as thick as its frame (2026-11-18); the box is held to it too, at
/// the user's request the same day. A circle's Depth starts at 1, a box's
/// Thickness at 2, and a form glazed over MCP keeps the size it had, so
/// such a window is built at least this deep (see [`depth`] and [`cube`]),
/// as a form of hedge is built at least as thick as a hedge.
pub const LEAST_WINDOW: i32 = 3;

/// The narrowest a pane may be asked to be. A hexagon five microbricks
/// across is a blob with a bar round it: its six corners are a microbrick
/// apart and a cell cannot show them.
pub const LEAST_PANE: i32 = 6;
/// The widest. A pane wider than this is a wall of glass with a frame at
/// its edge, which is the plain form in the pane's colour; and at 64 a
/// pane is still well inside the longest brick.
pub const MOST_PANE: i32 = 64;
/// The narrowest bar. One microbrick reads on a flat face, as the rails
/// of the user's greenhouse do.
pub const LEAST_FRAME: i32 = 1;
/// The widest bar. Past four the frame is more than the glass on all but
/// the largest panes.
pub const MOST_FRAME: i32 = 4;
/// The narrowest bar that runs at an angle to the grid: a dome's, an
/// arch's purlins, a circle's rings and spokes. A band of cells whose
/// middles lie within half a bar of a line is unbroken only if it is at
/// least the cell's own width measured across the line, which is up to
/// the square root of 2 at 45 degrees. A bar of 1 there falls apart into
/// single cells touching at their corners.
pub const CURVED_FRAME: i32 = 2;
/// How thick a pane on a curved face is. A sheet one cell thick at an
/// angle to the grid leaves holes, where it passes between the middles of
/// two cells and fills less than half of either; two cells thick it is
/// whole at every angle.
const CURVED_PANE: f64 = 2.0;

/// The most panes across one of a geodesic dome's twenty triangles (its
/// frequency). A sphere glazed at it has 10 x 63 x 63 + 2 = 39,692 panes,
/// which is far past what anyone builds and keeps the table of their
/// middles under a megabyte.
const MOST_FREQUENCY: usize = 63;
/// The most octagons along one of the six faces of the cube an octagon
/// dome is laid out on: 6 x 81 x 81 = 39,366 of them, the same bound.
const MOST_FACE_CELLS: usize = 81;

/// The colour numbers of a glazed form's bricks (see `spec::Built::shades`):
/// the frame is the ground, the first colour, and the glass the second.
pub const FRAME: u8 = 0;
pub const PANE: u8 = 1;

impl Glass {
    /// How a form is glazed when glass is first chosen. Panes 16 each way,
    /// a little over half the 30 by 18 of the user's greenhouse, so that a
    /// dome of radius 30 has some forty of them; posts and rails 2 wide;
    /// and hexagons. How see-through the panes are is not a setting of the
    /// glass but the alpha of the panes' colour (see [`intensity`]).
    ///
    /// Plain, as glass was before the stained kind. Stained starts with
    /// pieces of 8, half a plain pane, so that a round window of radius 12
    /// has three rings of them; a lead of 1, the thinnest that parts every
    /// two pieces (see [`stained::Picture::lead`]); six colours; and a border
    /// of 2, a narrow band that leaves the most of a small face to its
    /// picture.
    pub const USUAL: Glass = Glass { width: 16, height: 16, post: 2, rail: 2, corners: 6, bars: Bars::Blocks, floor: false, kind: Kind::Plain, subject: Subject::Any, piece: 8, lead: 1, colours: 6, border: 2, seed: 1, pattern: Pattern::Random, direction: Direction::Along };

    /// Each setting brought within what it may be.
    pub fn clamped(self) -> Glass {
        let pane = |v: i32| v.clamp(LEAST_PANE, MOST_PANE);
        let bar = |v: i32| v.clamp(LEAST_FRAME, MOST_FRAME);
        Glass {
            width: pane(self.width),
            height: pane(self.height),
            post: bar(self.post),
            rail: bar(self.rail),
            corners: corners(self.corners),
            piece: self.piece.clamp(stained::LEAST_PIECE, stained::MOST_PIECE),
            lead: self.lead.clamp(stained::LEAST_LEAD, stained::MOST_LEAD),
            colours: self.colours.clamp(stained::LEAST_COLOURS, stained::MOST_COLOURS),
            border: self.border.clamp(0, stained::MOST_BORDER),
            ..self
        }
    }

    /// Whether the glass is stained.
    pub fn stained(&self) -> bool {
        self.kind == Kind::Stained
    }

    /// The plain kind's settings that lay a stained form's coloured pieces
    /// with the plain kind's own bars: panes the piece's size, `along` times
    /// as tall (the pieces along a curve), and bars the lead's width.
    fn as_pieces(self, along: i32) -> Glass {
        Glass { width: self.piece.clamp(stained::LEAST_PIECE, MOST_PANE), height: (self.piece * along).clamp(stained::LEAST_PIECE, MOST_PANE), post: self.lead, rail: self.lead, ..self }
    }

    /// The narrowest pane the bars are counted to leave: a plain pane's
    /// least, or a stained form's least piece, which is smaller.
    fn least(&self) -> i32 {
        if self.stained() { stained::LEAST_PIECE } else { LEAST_PANE }
    }
}

/// The most of [`CORNERS`] that is no more than `asked`, and 3 below that.
/// A save that asks for 4 or 7 is refused before it gets here (see
/// `report::fields`), so this only holds a value set in code.
pub fn corners(asked: i32) -> i32 {
    CORNERS.into_iter().rev().find(|&c| c <= asked).unwrap_or(CORNERS[0])
}

/// Whether the game's glass is more see-through at a higher intensity.
///
/// A brick's material has an intensity from 0 to 10 (`brdb`'s
/// `material_intensity`), and what it does to glass is written nowhere
/// the editor's authors have found. The user, who has seen it in the game,
/// says 0 is fully opaque and 10 fully transparent (2026-11-18): `true`.
/// This one constant turns the scale round if that is ever found to be
/// otherwise, and the test `alpha_maps_to_intensity` says which way it
/// runs.
pub const CLEARER_AT_HIGHER: bool = true;

/// How clear the game's glass is for a colour of `alpha` (of 255), in
/// tenths: 0 opaque, 10 wholly clear. It is the nearest tenth of how far
/// the alpha is below opaque, so 255 is 0, the panes' usual 51 is 8 and 0
/// is 10. These are the game's eleven steps, and the editor draws them too.
///
/// A brick's colour in the game is red, green and blue alone. What makes
/// it see-through is its material, glass, at an intensity of 0 to 10, so
/// an alpha is written as that material at that intensity (see
/// [`intensity`]), and the 256 alphas fall into eleven steps. Alphas from
/// 243 to 254 round to the first step, glass that is not seen through.
/// Such a brick is still written as glass and not as plastic: an alpha
/// below 255 says the colour is meant to be seen through (the user,
/// 2026-11-18), and glass at 0 still has the glass's shine, so the alpha
/// changes how the brick looks. Plastic there would make those twelve
/// alphas the same as 255.
pub fn tenths_clear(alpha: u8) -> u8 {
    // (rounded to the nearest; no alpha lies on a half)
    (((255 - alpha as u32) * 10 + 127) / 255) as u8
}

/// The intensity the game's glass is written with for a colour of
/// `alpha`: [`tenths_clear`], counted from whichever end
/// [`CLEARER_AT_HIGHER`] says is clear. With it true, 255 is 0, 51 is 8
/// and 0 is 10.
pub fn intensity(alpha: u8) -> u8 {
    let clear = tenths_clear(alpha);
    if CLEARER_AT_HIGHER { clear } else { 10 - clear }
}

/// The reverse of [`intensity`]: an alpha the game's glass at `intensity`
/// (0 to 10) is written from, so that a pane pasted from the game comes in
/// as a colour with alpha and goes out as the same glass. Never 255, which
/// would be plastic: glass not seen through is 254.
pub fn alpha_for(intensity: u8) -> u8 {
    let clear = if CLEARER_AT_HIGHER { intensity.min(10) } else { 10 - intensity.min(10) } as u32;
    (255 - (clear * 255 + 5) / 10).min(254) as u8
}

#[test]
fn every_intensity_comes_back_from_its_alpha() {
    for i in 0..=10 {
        assert_eq!(intensity(alpha_for(i)), i);
        assert!(alpha_for(i) < 255);
    }
}

/// Whether a form is one glass is laid on: a sphere (a dome, a segment),
/// an arch, a box, a circle and a spline (in either of its modes). Other
/// forms take no notice of their glass.
///
/// The spline was added with stained glass (2026-11-19), where the user
/// left it to the builder: a spline lying flat in one plane is the same
/// band, or the same filled outline, as an arch, and the arch's glazing
/// takes any band. A band is a greenhouse along the spline, a curved glass
/// wall where it stands upright, and a filled outline a window of that
/// outline (see [`outline`]). A spline that does not lie in one plane, or
/// is a round tube, has neither, and [`settle`] takes its glass off.
pub fn suits(form: Form) -> bool {
    matches!(form, Form::Sphere | Form::Arch(_) | Form::Cube | Form::Circle | Form::Spline | Form::Bezier)
}

/// Whether a form is a spline, of either mode.
fn spline(form: Form) -> bool {
    matches!(form, Form::Spline | Form::Bezier)
}

/// Whether a form will be glazed: it has glass and is a form that takes it.
pub fn glazed(spec: &Spec) -> bool {
    spec.glass.is_some() && suits(spec.form)
}

/// The depth a form is built at: a glazed circle's at least
/// [`LEAST_WINDOW`], and any other form's as asked.
pub fn depth(spec: &Spec) -> i32 {
    if glazed(spec) && (spec.form == Form::Circle || arched_window(spec) || outline_window(spec)) { spec.depth.max(LEAST_WINDOW) } else { spec.depth }
}

/// Whether a form is a filled, glazed spline: a window of its outline,
/// glazed through its depth as a round window is (see [`outline`]).
pub fn outline_window(spec: &Spec) -> bool {
    glazed(spec) && spec.fill && !spec.tube && spline(spec.form)
}

/// Whether a form is a filled, glazed arch: the arched window, glazed
/// through its depth as a round window is (see [`window`]).
pub fn arched_window(spec: &Spec) -> bool {
    glazed(spec) && spec.fill && !spec.tube && !spec.hedged() && matches!(spec.form, Form::Arch(_))
}

/// Whether a window glazed through its thickness is asked to be thinner
/// than [`LEAST_WINDOW`], and so is built deeper than asked: a round window
/// of Depth 1 or 2, a box glazed as one window through a length of 1 or 2,
/// or a glass box whose Thickness is under 3. For the panel to say so.
pub fn held_deeper(spec: &Spec) -> bool {
    if !glazed(spec) {
        return false;
    }
    match spec.form {
        Form::Circle => spec.depth < LEAST_WINDOW,
        Form::Arch(_) => arched_window(spec) && spec.depth < LEAST_WINDOW,
        Form::Spline | Form::Bezier => outline_window(spec) && spec.depth < LEAST_WINDOW,
        Form::Cube => match built_box(spec) {
            Some((true, _)) => asked_wall(spec) < LEAST_WINDOW,
            Some((false, len)) => len.iter().min().is_some_and(|&l| l < LEAST_WINDOW),
            None => false,
        },
        _ => false,
    }
}

/// Whether a glazed box is built as a glass box, its six faces glazed
/// each on its own; `false` where it is one window through its shortest
/// length, or is not a glazed box. For the panel, which offers a solid
/// floor only where there is one.
pub fn glass_box(spec: &Spec) -> bool {
    glazed(spec) && spec.form == Form::Cube && built_box(spec).is_some_and(|(room, _)| room)
}

/// A box's lengths as it is built, at brick size 1 and snapped to the
/// lattice, and whether it [`has_room`] for a glass box; `None` for a box
/// with no middle.
fn built_box(spec: &Spec) -> Option<(bool, [i32; 3])> {
    let spec = spec.snapped();
    let &middle = spec.points.first()?;
    let len = crate::spec::cube_sides(&spec, middle).map(|(lo, hi)| (hi - lo) as i32);
    Some((has_room(&spec, len), len))
}

/// The wall a box's Thickness asks for, in whole cells.
fn asked_wall(spec: &Spec) -> i32 {
    spec.thick.round().max(1.0) as i32
}

/// How deep each wall of a glass box is built: its Thickness, held to
/// [`LEAST_WINDOW`] so that the pane is set into the wall on both faces.
fn box_wall(spec: &Spec) -> i32 {
    asked_wall(spec).max(LEAST_WINDOW)
}

/// Whether a box `len` long along each axis is glazed as a glass box,
/// each of its faces a wall of glass: whether every side holds two walls
/// back to back with a gap of at least a cell between them, the walls
/// being [`box_wall`] deep. Any other box is one window through its
/// shortest length. Whether the box is filled does not matter: a glazed
/// box is hollow either way, as the user decided (2026-11-18). Before
/// that a filled box, the Cube's usual state, was one window through its
/// shortest length, with a single pane in the middle of the cube.
///
/// The gap keeps the two windows apart: with none, the two walls of a box
/// 6 through would make one slab with two panes in it, which reads as
/// neither a box nor a window. A glass box with the usual walls of 3 is
/// therefore at least 7 along every side.
fn has_room(spec: &Spec, len: [i32; 3]) -> bool {
    let wall = box_wall(spec);
    len.iter().all(|&l| 2 * wall < l)
}

/// How many corners a glazed sphere's windows have at its size, which may
/// be fewer than its glass asks for (see [`tiling::corners_used`]); `None`
/// for any other form. For the panel and MCP to say so.
pub fn corners_used(spec: &Spec) -> Option<i32> {
    let glass = spec.glass.filter(|_| spec.form == Form::Sphere)?.clamped();
    let radius = (spec.stretch.max(DVec3::splat(0.05)) * spec.radius).min_element();
    Some(tiling::corners_used(radius, glass.post.max(CURVED_FRAME) as f64, glass.corners))
}

/// How far into a cell's neighbours a value at its corners can be trusted:
/// half the cell's diagonal. A cell whose eight corners are all further
/// than this outside a solid has none of it, and all further inside is
/// whole. (`fit_volume`'s own `CELL_REACH`, for the same test.)
const CELL_REACH: f64 = 0.87;

/// A form glazed: its bricks, frame and pane told apart in `shades`.
/// `None` where the form is not one that is glazed, or is one in a shape
/// glass is not laid on (a filled or round arch, a round tube, a box with
/// points added), which is then built plain. So is a form whose box is
/// more than [`Spec::most_cells`] cells: glass keeps three bytes for
/// every cell of the box, as `fit_volume` keeps one, and is held to the
/// same bound.
///
/// `spec` is the form as the lattice has it (snapped, at brick size 1),
/// and `solid` and `path` are what `spec::solid` made of it.
pub(crate) fn fit(spec: &Spec, solid: &Solid, path: &[DVec3], threads: Threads) -> Option<Built> {
    let laid = lay(spec, solid, threads)?;
    let mut built = laid.finish(faces(spec) != Faces::Cubes, spec.max_ext.max(1) as usize, threads);
    built.path = path.to_vec();
    Some(built)
}

/// The cells of a glazed form, fitted and told frame or glass (see [`fit`]).
fn lay(spec: &Spec, solid: &Solid, threads: Threads) -> Option<Laid> {
    let glass = spec.glass?.clamped();
    let flat = |min: &[i32; 2], max: &[i32; 2], w0: &i32, depth: &i32| Flat { min: *min, max: *max, w0: *w0, depth: *depth };
    let face = face(spec, solid);
    match (spec.form, solid) {
        (Form::Sphere, _) => sphere(spec, glass, threads),
        (Form::Arch(_) | Form::Spline | Form::Bezier, Solid::Flat { region: region @ (Region::Stroke(stroke) | Region::Legs { band: stroke, .. }), axis, min, max, w0, depth }) => arch(spec, glass, region, stroke, *axis, flat(min, max, w0, depth)),
        (Form::Arch(_), Solid::Flat { region: Region::Both(stroke, fill), axis, min, max, w0, depth }) => window(spec, glass, stroke, fill, *axis, flat(min, max, w0, depth), face, crate::spec::window_opening(spec)),
        (Form::Spline | Form::Bezier, Solid::Flat { region: Region::Fill(fill), axis, min, max, w0, depth }) => outline(spec, glass, fill, *axis, flat(min, max, w0, depth), face),
        (Form::Circle, Solid::Flat { region, axis, min, max, w0, depth }) => circle(spec, glass, region, *axis, flat(min, max, w0, depth), face),
        (Form::Cube, _) if spec.pulls.is_empty() => cube(spec, glass),
        _ => None,
    }
}

/// What a stained form's flat face is drawn as: a picture (which of them)
/// or coloured pieces; `None` for plain glass. Chosen from the form alone,
/// by [`subject_for`], so that the panel's [`settle`] and the build agree.
fn face(spec: &Spec, solid: &Solid) -> Option<Subject> {
    let glass = spec.glass.filter(Glass::stained)?;
    Some(subject_for(glass, across(spec, Some(solid))))
}

/// The subject a stained form is drawn in, from what is asked and how many
/// microbricks across its face is (`None` where it has no flat face to
/// carry a picture): a picture asked for on a face large enough for one,
/// or the rose or coloured pieces, as the seed chooses, where Any is
/// asked; and coloured pieces anywhere else. [`settle`] sets a picture
/// asked for where none can be to Geometric before the form is built, and
/// says why.
fn subject_for(glass: Glass, across: Option<i32>) -> Subject {
    let room = across.is_some_and(|a| a >= PICTURE_FROM);
    match glass.subject {
        _ if !room => Subject::Geometric,
        Subject::Any => [Subject::Floral, Subject::Geometric][(stained::mix(glass.seed, 0x5b1e) % 2) as usize],
        asked => asked,
    }
}

/// How many microbricks across, in its shorter direction, a stained form's
/// flat face is; `None` for a form with no flat face to carry a picture: a
/// sphere, a band (a greenhouse, a spline's), a ring. A round window's face
/// is its disc, an arched window's its whole outline, a spline's its
/// filled outline, each measured on the box `spec::planar` lays it in, less
/// the cell of room that box has on each side; a box's is its largest
/// face's opening inside its walls, the most a face of it has room for.
///
/// `solid` is the form's, where the caller has it, and is made otherwise.
fn across(spec: &Spec, solid: Option<&Solid>) -> Option<i32> {
    match spec.form {
        Form::Cube => {
            let spec = spec.snapped();
            let middle = *spec.points.first()?;
            let len = crate::spec::cube_sides(&spec, middle).map(|(lo, hi)| (hi - lo) as i32);
            let opening = if has_room(&spec, len) { len.map(|l| l - 2 * box_wall(&spec)) } else { len };
            if has_room(&spec, len) {
                (0..3).map(|k| opening[(k + 1) % 3].min(opening[(k + 2) % 3])).max()
            } else {
                let through = (0..3).rev().min_by_key(|&k| len[k]).unwrap_or(2);
                Some(opening[(through + 1) % 3].min(opening[(through + 2) % 3]))
            }
        }
        Form::Circle | Form::Arch(_) | Form::Spline | Form::Bezier if spec.fill && !spec.tube && !spec.hedged() => {
            let made;
            let solid = match solid {
                Some(solid) => solid,
                None => {
                    made = crate::spec::solid_of(&spec.snapped()).ok()?;
                    &made
                }
            };
            match solid {
                Solid::Flat { region: Region::Fill(_) | Region::Both(..), min, max, .. } => Some((max[0] - min[0]).min(max[1] - min[1]) - 2),
                _ => None,
            }
        }
        _ => None,
    }
}

/// Whether a glazed form has a flat face that can carry a picture at some
/// size: a filled circle, arch or spline, and a box. The panel offers the
/// Subject only there; a sphere, a band and a ring are stained in
/// coloured pieces alone.
pub fn takes_pictures(spec: &Spec) -> bool {
    glazed(spec) && across(spec, None).is_some()
}

/// Whether a glazed form's face is large enough for a picture now, at
/// least [`PICTURE_FROM`] across: for the panel to say what Any chose, or
/// that a picture needs a larger face.
pub fn picture_fits(spec: &Spec) -> bool {
    glazed(spec) && across(spec, None).is_some_and(|a| a >= PICTURE_FROM)
}

/// Whether a glazed form is a band: an arch or a spline built as a band
/// and not filled, a greenhouse or a curved wall, whose glass curves along
/// its length.
pub fn band(spec: &Spec) -> bool {
    matches!(spec.form, Form::Arch(_) | Form::Spline | Form::Bezier) && !spec.fill && !spec.tube && !spec.hedged()
}

/// How a stained form's coloured pieces are laid out: as asked, or where
/// Any is asked the form's own, stripes along a band's curve (the user,
/// 2026-11-19: greenhouses and bands "start as Geometric, Striped, Along")
/// and random pieces elsewhere, a dome's among them ("It looks good for
/// spheres, particularly").
pub fn pattern_used(spec: &Spec) -> Pattern {
    match spec.glass {
        Some(glass) if glass.subject != Subject::Any => glass.pattern,
        _ if band(spec) => Pattern::Striped,
        _ => Pattern::Random,
    }
}

/// How a stained form starts when Stained Glass is chosen in the panel: a
/// band in stripes along its curve, any other form as stained glass starts
/// (Any, which on a dome is random pieces).
pub fn stained_start(spec: &Spec, glass: Glass) -> Glass {
    let glass = Glass { kind: Kind::Stained, ..glass };
    if band(spec) { Glass { subject: Subject::Geometric, pattern: Pattern::Striped, direction: Direction::Along, ..glass } } else { glass }
}

/// What a stained form is built in, for the panel and MCP to say: the
/// subject the seed chose where Any is asked, coloured pieces where the
/// form has no face for a picture. `None` for a form not glazed or not
/// stained.
pub fn subject_used(spec: &Spec) -> Option<Subject> {
    let glass = spec.glass.filter(|g| g.stained() && glazed(spec))?.clamped();
    Some(subject_for(glass, across(spec, None)))
}

/// Set a glazed form's glass to what will be built, where it cannot be
/// built as asked, and say what was built and why (the user's rule,
/// 2026-11-19: "If it falls back, a clear fallback message must be shown
/// and why, and it must actually set the correct [setting]"). `None` where
/// it is built as asked.
///
/// - A stained form asked for a picture where its face cannot carry one
///   has its Subject set to Geometric: a face under [`PICTURE_FROM`]
///   across, or a form with no flat face (a sphere, a band, a ring).
/// - A spline that does not lie in one plane, or is a round tube, has no
///   band or outline to glaze, and its glass is taken off: its Texture is
///   then none, which is what it is built as.
/// - A ring, an unfilled circle, takes no glass (the user, 2026-11-20):
///   its Fill is ticked, and it is a round window.
/// - A frame of Poles is not built yet: Frame is set to Blocks, which is
///   what is built (the user, 2026-11-20: hide Poles until it is built).
///
/// Every fallback that applies is made and said, one sentence after
/// another, so that one note does not hide the next until the form is
/// built again.
pub fn settle(spec: &mut Spec) -> Option<String> {
    let mut notes: Vec<String> = Vec::new();
    settle_each(spec, &mut notes);
    (!notes.is_empty()).then(|| notes.join(" "))
}

/// [`settle`]'s fallbacks, each with its note added to `notes`.
fn settle_each(spec: &mut Spec, notes: &mut Vec<String>) {
    let Some(mut glass) = spec.glass.filter(|_| suits(spec.form)) else { return };
    if spline(spec.form) && (spec.tube || !lies_flat(spec)) {
        spec.glass = None;
        let why = if spec.tube { "a round tube has no band or outline to glaze" } else { "its points do not lie in one plane along the grid, so it has no flat band or outline to glaze" };
        notes.push(format!("A spline takes glass only lying flat: {why}. It is built without glass, and its Texture is set to none."));
        return;
    }
    // Poles: designed, not built (docs/plan/glass.md, The frame). The save
    // keeps the word, so a form saved with it opens; it is built as blocks
    // and the setting says so, as every fallback does.
    if glass.bars == Bars::Poles {
        glass.bars = Bars::Blocks;
        spec.glass = Some(glass);
        notes.push("A frame of poles is not built yet, so the frame is blocks: Frame is set to Blocks.".to_string());
    }
    // A ring glazed: Fill ticked. Kept ticked, too, when the player unticks
    // it on a glazed circle, and not the glass taken off: the glass holds
    // what the player chose for it (its kind, its subject, its panes and
    // its colours), which taking it off would throw away, where keeping
    // Fill throws away nothing, and the note says how to have the ring:
    // take the glass off first. MCP and a save are told the same way.
    if spec.form == Form::Circle && !spec.fill {
        spec.fill = true;
        notes.push("A ring takes no glass: its glass is a round window, which is filled. Fill is ticked; for a ring, set Texture to none first.".to_string());
    }
    // Diagonal stripes on a curve: Along, with a note (the user, 2026-11-19, decided against diagonal stripes on a curved form)
    if glass.stained() && band(spec) && pattern_used(spec) == Pattern::Striped && glass.direction == Direction::Diagonal {
        glass.direction = Direction::Along;
        spec.glass = Some(glass);
        notes.push("Diagonal stripes are for a flat window: on a curve they would cross every ramp of its gentle slopes. This band is striped along its curve: Direction is set to Along.".to_string());
        return;
    }
    if !glass.stained() || !stained::PICTURES.contains(&glass.subject) {
        return;
    }
    let asked = SUBJECTS.iter().find(|s| s.0 == glass.subject).map_or("", |s| s.1);
    let note = match across(spec, None) {
        Some(a) if a >= PICTURE_FROM => return,
        Some(a) => format!("A {asked} picture needs a face at least {PICTURE_FROM} microbricks across, and this one is {a}, so its glass is coloured pieces: Subject is set to Geometric."),
        None => {
            let why = match spec.form {
                Form::Sphere => "a sphere or a dome is stained in its own geodesic panes, each one colour",
                _ if !spec.fill => "a band curves along its length, and a picture would cut across the curve, so its pieces follow the curve instead",
                _ => "this form has no flat face for a picture",
            };
            format!("No {asked} picture here: {why}. Its glass is coloured pieces: Subject is set to Geometric.")
        }
    };
    spec.glass = Some(Glass { subject: Subject::Geometric, ..glass });
    notes.push(note);
}

/// Whether a spline's points lie in one plane across an axis of the grid,
/// as `spec::curve` asks of a band or outline it lays flat.
fn lies_flat(spec: &Spec) -> bool {
    let p = &spec.points;
    p.is_empty() || (0..3).any(|a| p.iter().all(|q| (q[a] - p[0][a]).abs() < 1e-6))
}

/// How a glazed form's own faces are laid, where the surface of the
/// frame's or the glass's solid crosses a cell (see the module's notes).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Faces {
    /// A whole cube where the cell's middle is inside, and nothing where
    /// it is not: a sphere or a dome, at the user's request.
    Cubes,
    /// The best of `fit_volume`'s shapes for the cell, as the plain form's
    /// cells are fitted, wedges among them where `true` (the form's own
    /// Wedges setting): an arch's and a circle's faces.
    Sloped(bool),
}

/// How a glazed form's own faces are laid: cubes on a sphere, sloped on an
/// arch and a circle. A box's are whole cells either way.
fn faces(spec: &Spec) -> Faces {
    match spec.form {
        Form::Arch(_) | Form::Circle | Form::Spline | Form::Bezier => Faces::Sloped(spec.wedges),
        _ => Faces::Cubes,
    }
}

/// What one cell holds, as a corner mask ([`CUBE`], a sloped shape, or 0
/// for nothing); its samples where it is fitted with sloped shapes, for
/// `fit_volume`'s passes; and, to measure the fit as `fit_volume` does, how
/// many of the cell's 64 samples the solid fills and how many of them the
/// brick, or the empty cell, gets wrong.
#[derive(Clone, Copy)]
struct Choice {
    mask: u8,
    bits: Option<u64>,
    inside: u32,
    wrong: u32,
}

impl Choice {
    const WHOLE: Choice = Choice { mask: CUBE, bits: None, inside: (K * K * K) as u32, wrong: 0 };

    /// From the samples the solid fills and the corners it holds: the
    /// least disagreement, then the shape whose corners best match the
    /// solid's, ties broken as `fit_volume::classify` breaks them (see
    /// `least_unshared`).
    fn of(bits: u64, corners: u8, wedges: bool) -> Choice {
        let all = patterns();
        let offered = if wedges { all } else { &all[..2] };
        let mut scores = [(0u32, 0u32); 30];
        for (score, (mask, pattern)) in scores.iter_mut().zip(offered) {
            *score = ((bits ^ pattern).count_ones(), (corners ^ mask).count_ones());
        }
        let (mask, pattern) = offered[least_unshared(&scores[..offered.len()], 2)];
        Choice { mask, bits: Some(bits), inside: bits.count_ones(), wrong: (bits ^ pattern).count_ones() }
    }
}

/// Where one cell's samples are: the cell's 64 sample points and 8
/// corners, as `fit_volume` places them, and its middle, which decides
/// what it holds where the faces are cubes (where they are, the samples
/// only measure the fit). For a cell of a flat outline
/// pushed through a depth (an arch, a circle), the points are those of
/// the outline's cell that each sample lies over, in the plane of the
/// outline, so the outline is fitted once for every cell along the depth.
struct Cell {
    point: [DVec3; 64],
    corner: [DVec3; 8],
    middle: DVec3,
}

impl Cell {
    /// The cell whose low corner is `low`.
    fn at(low: DVec3) -> Cell {
        let k = K as f64;
        Cell {
            point: std::array::from_fn(|s| low + DVec3::new((s % K) as f64 + 0.5, (s / K % K) as f64 + 0.5, (s / (K * K)) as f64 + 0.5) / k),
            corner: std::array::from_fn(|c| low + DVec3::new((c & 1) as f64, (c >> 1 & 1) as f64, (c >> 2) as f64)),
            middle: low + DVec3::splat(0.5),
        }
    }

    /// The cell of a flat outline whose low corner is `low` (in the
    /// outline's plane, `z` 0), as a cell of the slab it is pushed into
    /// across `axis`: each of the slab's samples and corners is the point
    /// of the outline it lies over.
    fn over(low: DVec2, axis: usize) -> Cell {
        let (ua, va) = plane_axes(axis);
        let k = K as f64;
        // (a sample's or a corner's place in the slab's cell, as a place in the outline's)
        let sample = |at: [usize; 3]| DVec3::new(low.x + (at[ua] as f64 + 0.5) / k, low.y + (at[va] as f64 + 0.5) / k, 0.0);
        let corner = |at: [usize; 3]| DVec3::new(low.x + at[ua] as f64, low.y + at[va] as f64, 0.0);
        Cell {
            point: std::array::from_fn(|s| sample([s % K, s / K % K, s / (K * K)])),
            corner: std::array::from_fn(|c| corner([c & 1, c >> 1 & 1, c >> 2])),
            middle: DVec3::new(low.x + 0.5, low.y + 0.5, 0.0),
        }
    }

    /// The cell against the solid `f` (negative inside): a whole cube
    /// where its middle is strictly inside, and nothing where it is not.
    /// `None` where the solid does not reach the cell. A cell whose middle
    /// lies on the surface is exactly half full either way; it is left
    /// empty, and so is its mirror image, so the outline stays the mirror
    /// image of itself.
    fn kept(&self, f: &impl Fn(DVec3) -> f64) -> Option<Choice> {
        let corner = self.corner.map(f);
        if corner.iter().all(|&v| v > CELL_REACH) {
            return None;
        }
        if corner.iter().all(|&v| v < -CELL_REACH) {
            return Some(Choice::WHOLE);
        }
        // (the samples, strictly inside as `fit_volume` samples, counted only where the surface crosses the cell)
        let inside = self.point.iter().filter(|p| f(**p) < 0.0).count() as u32;
        let kept = f(self.middle) < 0.0;
        Some(Choice { mask: if kept { CUBE } else { 0 }, bits: None, inside, wrong: if kept { (K * K * K) as u32 - inside } else { inside } })
    }

    /// The cell fitted against the solid `f` (negative inside) with the
    /// best of `fit_volume`'s shapes, wedges among them if `wedges`; `None`
    /// where the solid does not reach it.
    fn fitted(&self, f: &impl Fn(DVec3) -> f64, wedges: bool) -> Option<Choice> {
        let corner = self.corner.map(f);
        if corner.iter().all(|&v| v > CELL_REACH) {
            return None;
        }
        if corner.iter().all(|&v| v < -CELL_REACH) {
            return Some(Choice::WHOLE);
        }
        // (strictly inside, as `fit_volume` samples)
        let bits = (0..64).fold(0u64, |bits, s| bits | ((f(self.point[s]) < 0.0) as u64) << s);
        let corners = (0..8).fold(0u8, |m, c| m | ((corner[c] <= 0.0) as u8) << c);
        Some(Choice::of(bits, corners, wedges))
    }

    /// The cell laid against the solid `f` as `faces` says.
    fn against(&self, f: &impl Fn(DVec3) -> f64, faces: Faces) -> Option<Choice> {
        match faces {
            Faces::Cubes => self.kept(f),
            Faces::Sloped(wedges) => self.fitted(f, wedges),
        }
    }

    /// The cell as frame or glass, and which it is (`true` for glass):
    /// frame where its middle is inside a bar (`bar` is how far a place is
    /// outside the bars, negative inside), laid against the frame's `wall`,
    /// and glass elsewhere, laid against the glass's `sheet`. The whole
    /// cell is one or the other, so the side of a bar is a step of whole
    /// cells whichever way the faces are laid: a sloped shape comes only
    /// where the wall's or the sheet's own surface crosses the cell.
    fn told(&self, wall: &impl Fn(DVec3) -> f64, sheet: &impl Fn(DVec3) -> f64, bar: &impl Fn(DVec3) -> f64, faces: Faces) -> Option<(Choice, bool)> {
        if bar(self.middle) <= 0.0 {
            self.against(wall, faces).map(|c| (c, false))
        } else {
            self.against(sheet, faces).map(|c| (c, true))
        }
    }
}

/// Where a flat outline pushed through a depth lies: its outline's cells
/// `min..max` in the plane across `axis`, and cells `w0..w0 + depth`
/// along the axis (`Solid::Flat`'s own).
#[derive(Clone, Copy)]
struct Flat {
    min: [i32; 2],
    max: [i32; 2],
    w0: i32,
    depth: i32,
}

/// The cells of a form's box, each kept or not and told frame or pane,
/// before they are joined into bricks.
///
/// Flat arrays, one byte a cell and x fastest, as `fit_volume::classify`
/// keeps its own, so that its passes over them (`drop_spikes`,
/// `stretch_ramps`, `merge`) can be run here unchanged.
struct Laid {
    min: [i32; 3],
    n: [usize; 3],
    /// each cell's brick, as a corner mask (0 for none)
    shape: Vec<u8>,
    /// each cell's part: [`FRAME`] (the frame, or a stained form's lead),
    /// [`PANE`] (plain glass), or a stained form's colour of glass
    part: Vec<u8>,
    /// the samples of every cell fitted with sloped shapes where the surface crosses it, by index, in order
    sampled: Vec<(usize, u64)>,
    inside: u64,
    wrong: u64,
}

impl Laid {
    /// `None` for a box of more than `most` cells ([`Spec::most_cells`]).
    fn new(min: [i32; 3], n: [usize; 3], most: i64) -> Option<Laid> {
        let cells = n[0].checked_mul(n[1])?.checked_mul(n[2])?;
        (cells as i64 <= most).then(|| Laid { min, n, shape: vec![0; cells], part: vec![FRAME; cells], sampled: Vec::new(), inside: 0, wrong: 0 })
    }

    fn index(&self, at: [usize; 3]) -> usize {
        at[0] + self.n[0] * (at[1] + self.n[1] * at[2])
    }

    /// Put a cell's choice in place. Cells must be put in the order of
    /// their index, so that `sampled` is in order.
    fn put(&mut self, index: usize, choice: Choice, part: u8) {
        self.shape[index] = choice.mask;
        self.part[index] = part;
        if let Some(bits) = choice.bits {
            self.sampled.push((index, bits));
        }
        self.inside += choice.inside as u64;
        self.wrong += choice.wrong as u64;
    }

    /// The cells as bricks: where the faces are `sloped`, spikes taken off
    /// and ramps stretched over the whole, as `fit_volume` does; then the
    /// cells of each part joined among themselves, the frame's first, so
    /// that no brick is part frame and part glass, nor of two colours of
    /// stained glass. A stretched ramp takes the part its middle cell is.
    ///
    /// Each part is joined over the whole box, one pass each: a stained
    /// form has at most nine, and a pass is a few milliseconds over the
    /// largest box glass is laid in, where cutting out each part's own box
    /// first would cost as much to find. Plain glass, frame then pane, is
    /// joined exactly as it was before there were more parts.
    ///
    /// Shape first: a stained form's ramps are stretched exactly as plain
    /// glass's are, whatever their colours, and each stretched ramp is then
    /// one colour, its middle cell's (the user, 2026-11-19: "textures
    /// shouldn't significantly alter form topology or shape"). Stretched
    /// only over cells of one colour, as they first were, a long ramp on a
    /// gentle slope broke into one-cell steps wherever a colour or a lead
    /// line crossed its run. The price is that on a gentle slope a colour's
    /// or a lead's edge comes at the end of a ramp's run and not at a cell
    /// (see `lead_runs_round_every_colour`).
    fn finish(mut self, sloped: bool, max_ext: usize, threads: Threads) -> Built {
        let n = self.n;
        let mut wrong = self.wrong as i64;
        let mut bricks = Vec::new();
        let mut shades = Vec::new();
        if sloped {
            wrong += drop_spikes(&mut self.shape, &self.sampled, n);
            let (stretched, saved) = stretch_ramps(&mut self.shape, &self.sampled, n, max_ext, threads);
            wrong -= saved as i64;
            for brick in stretched {
                let middle = [0, 1, 2].map(|k| brick.min[k] as usize + brick.ext[k] as usize / 2);
                shades.push(self.part[self.index(middle)]);
                bricks.push(brick);
            }
        }
        // (the parts there are, in order: the frame first, as before)
        let mut present = [false; 256];
        for (&mask, &part) in self.shape.iter().zip(&self.part) {
            present[part as usize] |= mask != 0;
        }
        for shade in (0..=255u8).filter(|p| present[*p as usize] || *p == FRAME || *p == PANE) {
            let cells: Vec<u8> = self.shape.iter().zip(&self.part).map(|(&mask, &part)| if part == shade { mask } else { 0 }).collect();
            let joined = merge(cells, n, max_ext);
            shades.resize(shades.len() + joined.len(), shade);
            bricks.extend(joined);
        }
        for b in &mut bricks {
            for k in 0..3 {
                b.min[k] += self.min[k];
            }
        }
        let per_cell = (K * K * K) as f64;
        Built { bricks, solid: self.inside as f64 / per_cell, error: wrong.max(0) as f64 / per_cell, path: Vec::new(), grain: 1, unmeasured: false, shades }
    }
}

/// How many panes fill `room` (the length less one bar), at about `pitch`
/// apart (a pane and a bar): as near that as a whole number allows, and
/// then held so that no pane is narrower than [`LEAST_PANE`] or wider than
/// [`MOST_PANE`]. One at the least, which in a room too short for even one
/// pane of the least width is a single smaller one. The two bounds always
/// leave a choice: the widest pitch is at least twice the narrowest, so
/// there is a whole number between the two counts.
///
/// `least` is the narrowest pane: [`LEAST_PANE`] for plain glass, and a
/// stained form's least piece for its pieces (see [`Glass::least`]).
fn panes(room: f64, pitch: f64, bar: f64, least: i32) -> usize {
    let near = (room / pitch).round();
    let fewest = (room / (MOST_PANE as f64 + bar)).ceil();
    let most = (room / (least as f64 + bar)).floor();
    near.max(fewest).min(most).max(1.0) as usize
}

/// Where the bars across a length of `len` cells go: the first cell of
/// each, `bar` wide, from 0 (one at each end) to `len - bar`, with the
/// panes between as near `pane` wide as [`panes`] allows. `None` where
/// there is no room for a pane between the two end bars.
///
/// Each bar is placed from the nearer end, so that the bars are the mirror
/// image of themselves about the middle: rounded from one end alone, a bar
/// half way between two cells goes the same way at both ends and the
/// middle pane is a cell off centre.
///
/// An even number of panes has a bar at the middle, which an odd `room`
/// cannot centre: it would stand half a cell to one side. There the count
/// is moved by one to an odd number, the nearer way that keeps the panes
/// within their limits, and is left as it is only if neither way does.
fn bars(len: i32, bar: i32, pane: i32, least: i32) -> Option<Vec<i32>> {
    if len < 2 * bar + 1 {
        return None;
    }
    let room = len - bar;
    let mut count = panes(room as f64, (pane + bar) as f64, bar as f64, least);
    // (stained quarries, counted with a smaller least pane, keep the count nearest square pieces: a quarry a cell off the middle is not seen, where a row of quarries 5 tall beside ones 8 wide is)
    if room % 2 == 1 && count % 2 == 0 && least == LEAST_PANE {
        let within = |n: usize| n >= 1 && (least..=MOST_PANE).contains(&(room / n as i32 - bar)) && room / n as i32 - bar + (room % n as i32 > 0) as i32 <= MOST_PANE;
        let wanted = room as f64 / (pane + bar) as f64;
        let ways = if wanted > count as f64 { [count + 1, count - 1] } else { [count - 1, count + 1] };
        if let Some(odd) = ways.into_iter().find(|&n| within(n)) {
            count = odd;
        }
    }
    let pitch = room as f64 / count as f64;
    Some((0..=count).map(|k| if 2 * k <= count { (k as f64 * pitch).round() as i32 } else { room - ((count - k) as f64 * pitch).round() as i32 }).collect())
}

/// For each of `len` cells, whether it is in a bar (see [`bars`]); all of
/// them where there is no room for a pane.
fn barred(len: i32, bar: i32, pane: i32, least: i32) -> Vec<bool> {
    let mut is = vec![bars(len, bar, pane, least).is_none(); len.max(0) as usize];
    for start in bars(len, bar, pane, least).unwrap_or_default() {
        for k in start..(start + bar).min(len) {
            is[k as usize] = true;
        }
    }
    is
}

/// For each of `len` cells along one side of a glass box's face, whether
/// it is frame: the `wall` cells at each end, where the walls of the
/// faces next to it cross it, and the bars across the opening between
/// them. The bars are counted as [`barred`] counts them along the opening
/// with a bar at each end, and those two end bars are the walls at the
/// edges. Counted along the whole side, as a window is, a pane next to an
/// edge lost the part of it the wall covered: with walls of 3 and posts of
/// 2, every pane at an edge was a cell narrower than the rest.
fn framed(len: i32, wall: i32, bar: i32, pane: i32, least: i32) -> Vec<bool> {
    let opening = len - 2 * wall;
    if opening < 1 {
        return vec![true; len.max(0) as usize];
    }
    let inner = barred(opening + 2 * bar, bar, pane, least);
    (0..len).map(|c| c < wall || c >= len - wall || inner[(c - wall + bar) as usize]).collect()
}

/// The middles of the bars along a length `len`, `bar` wide, with panes
/// about `pane` between them and one bar at each end: the first and the
/// last are `bar / 2` in from the ends. A curve's bars (an arch's
/// purlins, a circle's rings), which are not on the lattice and so are
/// placed where they fall.
fn middles(len: f64, bar: f64, pane: f64) -> Vec<f64> {
    if len < 2.0 * bar + 1.0 {
        return vec![len / 2.0];
    }
    let count = panes(len - bar, pane + bar, bar, LEAST_PANE);
    let pitch = (len - bar) / count as f64;
    (0..=count).map(|k| bar / 2.0 + k as f64 * pitch).collect()
}

/// How far `at` is from the nearest of `middles` (sorted), or infinitely
/// far where there are none.
fn from_nearest(middles: &[f64], at: f64) -> f64 {
    let after = middles.partition_point(|m| *m < at);
    let before = after.checked_sub(1).map_or(f64::INFINITY, |k| at - middles[k]);
    before.min(middles.get(after).map_or(f64::INFINITY, |m| m - at))
}

/// A box glazed: each face a window grid (see the module's notes).
///
/// Every cell is whole, since a box's faces lie on the lattice and its
/// bars along them, so nothing here is sampled: a cell of the box's wall
/// is frame or pane or empty by where it is.
///
/// A box with room for two walls and a gap along every side (see
/// [`has_room`]) is a glass box, solid or not. Each of its six faces is a
/// wall [`box_wall`] deep: its Thickness, and at least [`LEAST_WINDOW`].
/// Each wall has the frame round its edge, the bars across it, and its
/// panes at the middle of its depth, so the frame stands proud of the
/// glass inside the box as well as out. The inside is empty. A cell in two
/// walls at once is on an edge or a corner of the box, and is frame. With
/// the glass's `floor` the bottom wall is all frame, as a greenhouse stands
/// on solid ground. Any other box is one window through its shortest
/// length, as the plain cube lays a pattern through it: the frame round
/// its face and the bars across it are the box's whole depth, and the pane
/// is at the middle. A window less than [`LEAST_WINDOW`] through is built a
/// cell deeper on each face, so that its middle stays where it was: 1
/// through becomes 3, and 2 becomes 4.
///
/// Along x and y the bars are posts, with panes the glass's width between
/// them, and along z they are rails, with panes its height: a side wall's
/// panes are as wide and as tall as asked, and the roof's and the floor's
/// are the width both ways. Each face of a glass box counts its bars from
/// its own opening, the part of it inside the walls that cross it at its
/// edges (see [`framed`]), so all its panes are alike. Two faces that
/// share an edge have the same opening along it, and so the same bars,
/// which meet at the edge; one list of bars along each axis serves every
/// face.
///
/// A pane is one cell thick where the wall's depth is odd and two where it
/// is even, so that it is always at the middle and the frame stands as far
/// proud of it on one face as on the other.
///
/// Stained, each face is glazed in square pieces, quarries, in a grid of
/// lead: the same bars as plain glass with panes the piece's size both
/// ways and bars the lead's width, each quarry one colour by its place
/// (the user, 2026-11-19: a square form gets square windows). A face whose
/// opening is at least [`PICTURE_FROM`] across both ways has a picture in
/// place of its quarries: a square border of square corners and straight
/// bands, and inside it the picture, its large parts cut on a square grid
/// as quarries are (see [`stained::paint`]). The walls round the opening
/// and the edges stay frame, as in plain glass. Each face draws its picture
/// from a seed of its own, so the box shows six and not one six times.
fn cube(spec: &Spec, glass: Glass) -> Option<Laid> {
    let middle = *spec.points.first()?;
    let sides = crate::spec::cube_sides(spec, middle);
    let mut len = sides.map(|(lo, hi)| (hi - lo) as i32);
    let mut min = sides.map(|(lo, _)| lo as i32);
    // (the axis the plain cube is pushed through: the shortest, and of two as short the later)
    let through = (0..3).rev().min_by_key(|&k| len[k]).unwrap_or(2);
    let wall = box_wall(spec);
    let rooms = has_room(spec, len);
    if !rooms && len[through] < LEAST_WINDOW {
        min[through] -= 1;
        len[through] += 2;
    }
    let n = len.map(|l| l.max(0) as usize);
    // the pane's cells across a wall `depth` deep, from its outer face
    let sheet = |depth: i32| {
        let thick = if depth % 2 == 1 { 1 } else { 2.min(depth) };
        let from = (depth - thick) / 2;
        from..from + thick
    };
    // (stained, the bars are the lead and the panes the pieces, square)
    let laid_as = if glass.stained() { glass.as_pieces(1) } else { glass };
    // (along each axis, which cells are frame across a face: rails and the pane's height up z, posts and its width along x and y)
    let across: [Vec<bool>; 3] = std::array::from_fn(|k| {
        let (bar, pane) = if k == 2 { (laid_as.rail, laid_as.height) } else { (laid_as.post, laid_as.width) };
        if rooms { framed(len[k], wall, bar, pane, laid_as.least()) } else { barred(len[k], bar, pane, laid_as.least()) }
    });
    // (stained: along each axis, how many panes come before a cell, to colour each quarry by its place)
    let quarry: [Vec<u64>; 3] = std::array::from_fn(|k| across[k].iter().scan((0u64, true), |(count, was), &bar| { if *was && !bar { *count += 1; } *was = bar; Some(*count) }).collect());
    // (stained: each face's picture, low side and high, where its opening is large enough for one; a face is plane_axes(k) across, so up is z on every upright face)
    let edge = if rooms { wall } else { glass.lead };
    let pictures: [[Option<(stained::Picture, Vec<bool>)>; 2]; 3] = std::array::from_fn(|k| {
        std::array::from_fn(|side| {
            if !glass.stained() || (!rooms && (k != through || side == 1)) {
                return None;
            }
            let (a, b) = plane_axes(k);
            let (w, h) = (n[a], n[b]);
            let opening = (len[a] - 2 * edge).min(len[b] - 2 * edge);
            let subject = subject_for(glass, Some(opening));
            let stripes = stripes_of(spec).filter(|_| subject == Subject::Geometric);
            if !stained::PICTURES.contains(&subject) && stripes.is_none() {
                return None;
            }
            let inside: Vec<bool> = (0..w * h).map(|i| { let (u, v) = ((i % w) as i32, (i / w) as i32); u >= edge && v >= edge && u < len[a] - edge && v < len[b] - edge }).collect();
            let seed = stained::mix(glass.seed, (2 * k + side) as u64);
            let picture = match stripes {
                // (stripes across the face, counted from its middle across and its bottom up, as a window's are; each face its own order of colours)
                Some(direction) => {
                    let pitch = (glass.piece + glass.lead) as f64;
                    let keys: Vec<Option<u64>> = (0..w * h).map(|i| inside[i].then(|| stained::stripe(DVec2::new((i % w) as f64 + 0.5 - w as f64 / 2.0, (i / w) as f64 + 0.5 - edge as f64), direction, pitch, seed) as u64)).collect();
                    stained::Picture::of(w, h, &keys, |k| stained::stripe_colour(seed, k as i64, glass.colours))
                }
                None => stained::paint(subject, &stained::Canvas { w, h, inside, outline: stained::Outline::Square }, seed, glass.piece, glass.border),
            };
            let lead = picture.lead(glass.lead);
            Some((picture, lead))
        })
    });
    let mut laid = Laid::new(min, n, spec.most_cells)?;
    for z in 0..n[2] {
        for y in 0..n[1] {
            for x in 0..n[0] {
                let at = [x, y, z];
                let index = laid.index(at);
                let o = at.map(|v| v as i32);
                // (how far in from the nearer face along each axis)
                let inward: [i32; 3] = std::array::from_fn(|k| o[k].min(len[k] - 1 - o[k]));
                let (face, depth) = if rooms {
                    // (the walls the cell is in: counted and not listed, since this is asked of every cell of the box)
                    let mut walls = (0..3).filter(|&k| inward[k] < wall);
                    match (walls.next(), walls.next()) {
                        (None, _) => continue, // the room inside
                        // (a solid floor: low along z)
                        (Some(2), None) if glass.floor && o[2] < wall => (None, wall),
                        (Some(k), None) => (Some(k), wall),
                        _ => (None, wall), // an edge or a corner of the box
                    }
                } else {
                    (Some(through), len[through])
                };
                // (a stained face with a picture: lead or a colour of glass by the picture)
                let side = face.map_or(0, |k| (rooms && o[k] >= len[k] / 2) as usize);
                if let Some((picture, lead)) = face.and_then(|k| pictures[k][side].as_ref()) {
                    let k = face.unwrap_or(through);
                    let (a, b) = plane_axes(k);
                    let colour = picture.colour_at(at[a], at[b]).filter(|_| !lead[at[a] + n[a] * at[b]]);
                    match colour {
                        Some(colour) if sheet(depth).contains(&inward[k]) => laid.put(index, Choice::WHOLE, colour),
                        Some(_) => {}
                        None => laid.put(index, Choice::WHOLE, FRAME),
                    }
                    continue;
                }
                let pane = face.is_some_and(|k| {
                    let (a, b) = ((k + 1) % 3, (k + 2) % 3);
                    !across[a][at[a]] && !across[b][at[b]] && sheet(depth).contains(&inward[k])
                });
                let frame = face.is_none_or(|k| {
                    let (a, b) = ((k + 1) % 3, (k + 2) % 3);
                    across[a][at[a]] || across[b][at[b]]
                });
                if pane || frame {
                    let part = match face.filter(|_| pane && glass.stained()) {
                        // (a quarry: one colour by its face and its place on it)
                        Some(k) => {
                            let (a, b) = ((k + 1) % 3, (k + 2) % 3);
                            stained::piece_colour(glass.seed, ((2 * k + side) as u64) << 48 | quarry[a][at[a]] << 24 | quarry[b][at[b]], glass.colours)
                        }
                        None => plain(pane),
                    };
                    laid.put(index, Choice::WHOLE, part);
                }
            }
        }
    }
    Some(laid)
}

/// The cells of a flat outline pushed through a depth, glazed: each cell
/// of the outline decided once (`decide`, given its place in the outline,
/// x fastest, and its samples), and each slice of the depth taking from
/// that what it holds there (`slice`, given the slice's place along the
/// depth): its choice and its part, or nothing.
///
/// An arch and a circle are the same outline in every slice along their
/// axis, so the outline's cells are decided once each, and a form a
/// hundred deep costs no more to lay than one slice of it.
fn pushed<T>(axis: usize, flat: Flat, most: i64, decide: impl Fn(usize, &Cell) -> T, slice: impl Fn(&T, usize) -> Option<(Choice, u8)>) -> Option<Laid> {
    let (ua, va) = plane_axes(axis);
    let (nu, nv) = ((flat.max[0] - flat.min[0]).max(0) as usize, (flat.max[1] - flat.min[1]).max(0) as usize);
    let mut low = [0; 3];
    let mut n = [0; 3];
    (low[ua], low[va], low[axis]) = (flat.min[0], flat.min[1], flat.w0);
    (n[ua], n[va], n[axis]) = (nu, nv, flat.depth.max(0) as usize);
    let mut laid = Laid::new(low, n, most)?;
    let outline: Vec<T> = (0..nu * nv).map(|i| decide(i, &Cell::over(DVec2::new((flat.min[0] + (i % nu) as i32) as f64, (flat.min[1] + (i / nu) as i32) as f64), axis))).collect();
    for z in 0..n[2] {
        for y in 0..n[1] {
            for x in 0..n[0] {
                let at = [x, y, z];
                if let Some((choice, part)) = slice(&outline[at[ua] + nu * at[va]], at[axis]) {
                    let index = laid.index(at);
                    laid.put(index, choice, part);
                }
            }
        }
    }
    Some(laid)
}

/// The part a cell told frame or glass by [`Cell::told`] is, in plain glass.
fn plain(pane: bool) -> u8 {
    if pane { PANE } else { FRAME }
}

/// An arch glazed as a greenhouse (see the module's notes), or a spline's
/// band glazed the same way.
///
/// The arch is the flat band `spec::planar` made of it: `stroke` across
/// `axis`, filling `flat`. The purlins (rails) are bars across the band at
/// even steps of length along it, measured along the band's middle, one at
/// each foot; the ribs (posts) are slices of the whole band at even steps
/// along its depth, one at each end. Where the arch is too shallow for a
/// pane between two ribs it has no ribs, and is glazed along its curve
/// alone; where its band is too short for a pane between its feet, it is
/// frame.
///
/// A rib is the band's whole wall in its slices of the depth. Elsewhere a
/// cell is frame or glass by its middle (see [`Cell::told`]), so the sides
/// of a purlin are steps of whole cells. The band's own curved faces, and
/// the pane's, are fitted with sloped shapes ([`Faces::Sloped`]), as the
/// roof of the user's greenhouse is laid with wedges.
///
/// Stained, the frame is the plain greenhouse's, ribs, purlins and all,
/// cell for cell, and the stained kind's own lead lies in the pane:
/// the pieces a piece wide along the depth and [`stained::ALONG_CURVE`]
/// pieces long round the curve, and the lead between them the lead's width
/// (two at the least across the curve): pieces stretched along the curve,
/// so that a colour changes mostly along the straight depth and seldom
/// round the curve, and the lead between them follows the curve as a rib
/// does (the user, 2026-11-19: colour changes are kept from running across
/// a curve, "to maintain curvature"). Each piece is one colour, by its
/// place between the lead and the bars across the curve and along it.
///
/// The lead was laid as ribs and purlins of the whole wall, a piece apart,
/// which on a thick band stood each strip of glass at the bottom of a
/// slot as deep as the frame is proud of the pane: seen at any slant, the
/// slots' walls hid the glass, and only where the eye looked straight
/// down them, about the middle of the depth, was any colour seen (the
/// user, 2026-11-20, on a greenhouse thickened to stand on columns: "The
/// glass renders at the midpoint depth"). Lead in a window is a came
/// about the glass, not a wall; and a stained form is to keep the plain
/// form's frame (docs/plan/glass.md, Stained glass), which the slots did
/// not.
fn arch(spec: &Spec, glass: Glass, region: &Region, stroke: &Stroke, axis: usize, flat: Flat) -> Option<Laid> {
    let stained = glass.stained();
    // (the frame of the plain kind, whatever kind this is: see above)
    let frame = Glass { kind: Kind::Plain, ..glass };
    // (stained: stripes along the curve, stripes across it, or random pieces; see `pattern_used`)
    let striped = (stained && pattern_used(spec) == Pattern::Striped).then_some(glass.direction);
    let laid_as = glass.as_pieces(stained::ALONG_CURVE);
    let rail = frame.rail.max(CURVED_FRAME) as f64;
    let half_pane = (CURVED_PANE / 2.0).min(stroke.half());
    // how far along the band's middle each of its pieces starts
    let pieces = stroke.pieces();
    let mut along = Vec::with_capacity(pieces.len() + 1);
    along.push(0.0);
    for (a, b) in pieces {
        along.push(along.last().copied().unwrap_or(0.0) + a.distance(*b));
    }
    let length = along.last().copied().unwrap_or(0.0);
    // the purlins' middles; one bar the whole length where no pane fits between the feet
    let purlins = if length < 2.0 * rail + 1.0 { Vec::new() } else { middles(length, rail, frame.height as f64) };
    // how far along the band a place is, `None` off its ends
    let at = |p: DVec3| {
        let hit = stroke.nearest(p);
        (hit.seg != usize::MAX).then(|| along[hit.seg] + hit.t * (along[hit.seg + 1] - along[hit.seg]))
    };
    let bar = |p: DVec3| {
        if purlins.is_empty() {
            return f64::NEG_INFINITY;
        }
        at(p).map_or(f64::INFINITY, |s| from_nearest(&purlins, s) - rail / 2.0)
    };
    let ribs = bars(flat.depth, frame.post, frame.width, frame.least()).map_or_else(|| vec![false; flat.depth.max(0) as usize], |_| barred(flat.depth, frame.post, frame.width, frame.least()));
    // (the arch's whole outline: its band, run on down its piers, and the rectangles that square it above them; see `spec::legs`)
    let wall = |p: DVec3| region.eval(DVec2::new(p.x, p.y));
    let sheet = |p: DVec3| wall(p).max(stroke.nearest(p).d - half_pane);
    let faces = faces(spec);
    if !stained {
        return pushed(axis, flat, spec.most_cells, |_, cell| (cell.against(&wall, faces), cell.told(&wall, &sheet, &bar, faces)), |(rib, inner), w| if ribs[w] { rib.map(|c| (c, FRAME)) } else { inner.map(|(c, pane)| (c, plain(pane))) });
    }
    // The lead in the pane: across the curve a piece's length apart (or a
    // stripe's, striped across it; none, striped along it, where the
    // purlins at the feet bound each stripe), and along it a piece's width
    // apart (none, striped across it, where the ribs at the ends bound
    // each stripe).
    let lead_rail = laid_as.rail.max(CURVED_FRAME) as f64;
    let lead_purlins = match striped {
        _ if length < 2.0 * lead_rail + 1.0 => Vec::new(),
        Some(Direction::Along | Direction::Diagonal) => Vec::new(),
        Some(Direction::Across) => middles(length, lead_rail, glass.piece as f64),
        None => middles(length, lead_rail, laid_as.height as f64),
    };
    let lead_ribs = match striped {
        Some(Direction::Across) => vec![false; flat.depth.max(0) as usize],
        _ => bars(flat.depth, laid_as.post, laid_as.width, laid_as.least()).map_or_else(|| vec![false; flat.depth.max(0) as usize], |_| barred(flat.depth, laid_as.post, laid_as.width, laid_as.least())),
    };
    let leaded = |p: DVec3| !lead_purlins.is_empty() && at(p).is_some_and(|s| from_nearest(&lead_purlins, s) < lead_rail / 2.0);
    // The lead lies in the pane's cells, and not in the wall about them:
    // lead of the whole wall stood the glass of a thick band at the bottom
    // of a slot. Its cells are laid against a sheet a cell thicker than the
    // pane on each face, so that where the pane's face crosses a cell the
    // lead's is shaped otherwise (fuller): a ramp of the pane stretched
    // along its prism then stops at the lead, where laid against the pane's
    // own sheet it ran on over the lead and the next piece in one piece's
    // colour (`Laid::finish` stretches ramps whatever their colour).
    let lead_wall = |p: DVec3| wall(p).max(stroke.nearest(p).d - half_pane - LEAD_PROUD);
    // Each slice's place between the lead along the depth, and each cell's
    // between the lead across the curve, to colour the pieces by. By the
    // lead alone: a rib or a purlin of the frame that crosses a piece is a
    // bar laid over one piece of glass, which is one colour either side of
    // it, as a stripe is, so that the colour still changes seldom round the
    // curve.
    let between_ribs: Vec<u64> = lead_ribs.iter().scan((0u64, true), |(count, was), &lead| { if *was && !lead { *count += 1; } *was = lead; Some(*count) }).collect();
    let between_purlins = |p: DVec3| at(p).map_or(0, |s| lead_purlins.partition_point(|m| *m < s) as u64);
    pushed(axis, flat, spec.most_cells, |_, cell| (cell.against(&wall, faces), cell.told(&wall, &sheet, &bar, faces), between_purlins(cell.middle), leaded(cell.middle), cell.against(&lead_wall, faces)), |(rib, inner, purlin, lead, came), w| {
        if ribs[w] {
            return rib.map(|c| (c, FRAME));
        }
        // (the lead, where the cell is the pane's and not a bar of the frame's)
        if (lead_ribs[w] || *lead) && inner.is_some_and(|(_, pane)| pane) {
            return came.map(|c| (c, FRAME));
        }
        // (a piece's colour: by its place between the purlins and the ribs, or a stripe's by its place along whichever runs across it)
        let colour = match striped {
            Some(Direction::Across) => stained::stripe_colour(glass.seed, *purlin as i64, glass.colours),
            Some(_) => stained::stripe_colour(glass.seed, between_ribs[w] as i64, glass.colours),
            None => stained::piece_colour(glass.seed, purlin << 20 | between_ribs[w], glass.colours),
        };
        inner.map(|(c, pane)| (c, if pane { colour } else { FRAME }))
    })
}

/// How much thicker, on each face, the sheet a stained greenhouse's lead
/// is laid against is than its pane's, in cells: see [`arch`].
const LEAD_PROUD: f64 = 1.0;

/// How the bars of an arched window's head are laid: down from its
/// springing line in a grid, and in its head one of two ways.
///
/// AWAITING THE USER (2026-11-18): the rule that chooses between the two
/// is the coordinator's proposal, built to be swapped. A head at least
/// two fifths as tall as the window is wide (a round arch, a pointed one) is
/// laid as a cathedral window's: its mullions run on up into the head,
/// and a band of tracery follows the arch inside the frame. A flatter head
/// (a segmental, an elliptical or a low triangular arch) is laid as a
/// round window's: spokes from the middle of the springing line out to
/// the arch, and rings about the same middle.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Head {
    Cathedral,
    Radial,
}

/// Which way an arched window's head is barred, by its height (`rise`,
/// the arch's crown above its springing) against its width (`span`, foot
/// to foot). See [`Head`]: the rule awaits the user.
pub fn head(rise: f64, span: f64) -> Head {
    // (two fifths and not a half: a semicircle's crown stands a little under half its span above the springing as the band lies, measured from where the band leaves the upright)
    if rise >= 0.4 * span { Head::Cathedral } else { Head::Radial }
}

/// A filled arch glazed as a window: the arched window of the stained
/// glass plan (docs/plan/glass.md, The arched window), its head the
/// arch's own curve, as the user asked.
///
/// The outline is the band and everything it encloses down to its feet
/// (or, on legs, down to the ground): `stroke` the band, which is the
/// window's frame, and `fill` the opening. A sill a rail tall runs along
/// the bottom. Below the springing the opening is barred as a box's face
/// is, posts the glass's width apart and rails its height apart; the
/// head is barred as [`head`] chooses. The frame is the window's whole
/// depth, at least [`LEAST_WINDOW`], and the pane a cell or two thick at
/// its middle, as a round window's is; a cell is frame or glass by its
/// middle (see [`Cell::told`]), so the bars' sides are steps of whole
/// cells, and the outline's own curved faces are sloped.
///
/// Stained, the band and the sill are the frame as they are in plain
/// glass, so the window's outline and its sloped faces are the plain
/// window's cell for cell, and the opening inside them is the face: a
/// picture where it is large enough (see [`subject_for`]), and otherwise a
/// grid of quarries, coloured as a mirror image of themselves (see
/// [`stained_roles`]).
fn window(spec: &Spec, glass: Glass, stroke: &Stroke, fill: &Fill, axis: usize, flat: Flat, face: Option<Subject>, columns: Option<(f64, f64, f64)>) -> Option<Laid> {
    let (post, rail) = (glass.post.max(LEAST_FRAME) as f64, glass.rail.max(LEAST_FRAME) as f64);
    let pieces = stroke.pieces();
    let (first, last) = (pieces.first()?.0, pieces.last()?.1);
    // the opening's bottom, its springing (the arch's feet: the curve's lowest points that are not legs) and its sides
    let ends: Vec<DVec3> = pieces.iter().map(|p| p.0).chain([last]).collect();
    let crown = ends.iter().map(|p| p.y).fold(f64::NEG_INFINITY, f64::max);
    let half = stroke.half();
    // (on columns, from one column's inner face to the other's and down to the ground, where the band stops at the springing: see `spec::window_opening`)
    let (bottom, left, right) = match columns {
        Some((left, right, bottom)) => (bottom, left, right),
        None => (first.y.min(last.y), first.x.min(last.x) + half, first.x.max(last.x) - half),
    };
    // the springing: the lowest place where the band leaves the upright, found from where it turns inward
    let spring = ends.iter().filter(|p| (p.x - first.x).abs() > 0.25 && (p.x - last.x).abs() > 0.25).map(|p| p.y).fold(crown, f64::min).min(crown);
    let middle = (left + right) / 2.0;
    let width = right - left;
    let posts = middles(width, post, glass.width as f64).into_iter().map(|m| left + m).collect::<Vec<f64>>();
    let rails = middles((spring - bottom - rail).max(0.0), rail, glass.height as f64).into_iter().map(|m| bottom + rail + m).filter(|m| *m < spring - rail).collect::<Vec<f64>>();
    let layout = head(crown - spring, width + 2.0 * half);
    let rings = middles(width / 2.0, rail, glass.height as f64);
    let spokes = ((std::f64::consts::PI * width / 2.0) / (glass.width as f64 + post)).round().max(2.0) as usize;
    let bar = |p: DVec3| {
        let at = DVec2::new(p.x, p.y);
        // the band, the sill and the bars of the lower part
        let mut nearest = stroke.eval(p).min(at.y - (bottom + rail));
        // Everything outside the opening is frame: the band's outer half,
        // and the cells past its outer face that the outline's sloped
        // pieces are fitted in. Measured by the band alone, a cell whose
        // middle lay just past the band's outer face was outside every bar,
        // and so glass: thin sloped pieces of glass lay on top of the frame
        // all round the arch (the user, 2026-11-19: "Some thin glass pieces
        // are placed outside the arch, on top").
        nearest = nearest.min(-fill.eval(at));
        if at.y < spring || layout == Head::Cathedral {
            nearest = nearest.min(from_nearest(&posts, at.x) - post / 2.0);
        }
        if at.y < spring {
            nearest = nearest.min(from_nearest(&rails, at.y) - rail / 2.0);
            // (the springing line itself, a rail across under the head)
            nearest = nearest.min((at.y - spring).abs() - rail / 2.0);
        } else {
            match layout {
                // a band of tracery inside the frame, following the arch a pane's height in
                Head::Cathedral => nearest = nearest.min((stroke.nearest(p).d - (half + glass.height as f64 + rail / 2.0)).abs() - rail / 2.0),
                Head::Radial => {
                    let q = at - DVec2::new(middle, spring);
                    let r = q.length();
                    nearest = nearest.min(from_nearest(&rings, r) - rail / 2.0);
                    // spokes, folded about the middle so that the head is its own mirror image
                    let step = std::f64::consts::PI / spokes as f64;
                    let angle = q.y.atan2(q.x.abs());
                    let off = angle - (angle / step).round() * step;
                    nearest = nearest.min(r * off.sin().abs() - post / 2.0);
                }
            }
        }
        nearest
    };
    // (swollen a little, as the round window's outline is, so that a cell exactly half in is kept)
    const SWELL: f64 = 0.15;
    let wall = |p: DVec3| stroke.eval(p).min(fill.eval(DVec2::new(p.x, p.y))) - SWELL;
    let roles = match face {
        None => outline_roles(flat, |p| plain(bar(p) > 0.0)),
        Some(subject) => {
            // the frame: the band and the sill, as in plain glass
            let framed = |p: DVec3| stroke.eval(p) <= 0.0 || p.y < bottom + rail;
            let pitch = (glass.piece + glass.lead) as f64;
            let key = |p: DVec3| quarry(p, middle, bottom, pitch);
            stained_roles(glass, flat, subject, stripes_of(spec), stained::Outline::Arched, |p| fill.eval(DVec2::new(p.x, p.y)) < 0.0 && !framed(p), key, |k| stained::piece_colour(glass.seed, mirrored(k), glass.colours))
        }
    };
    windowed(spec, axis, flat, &wall, &roles)
}

/// Which quarry of a grid `pitch` apart a place is in, its columns
/// centred on `middle` and its rows counted up from `bottom`: the column
/// and the row, each moved up by 4096 to be whole, as one key.
fn quarry(p: DVec3, middle: f64, bottom: f64, pitch: f64) -> u64 {
    let column = ((p.x - middle) / pitch + 0.5).floor() as i64 + 4096;
    let row = ((p.y - bottom) / pitch).floor() as i64 + 4096;
    (column as u64) << 32 | row as u64
}

/// The direction a stained form's stripes run, where it is striped.
fn stripes_of(spec: &Spec) -> Option<Direction> {
    let glass = spec.glass.filter(Glass::stained)?;
    (pattern_used(spec) == Pattern::Striped).then_some(glass.direction)
}

/// A quarry's key (its column counted from the middle, and its row, each
/// moved up by 4096 to be whole) as its mirror image's: the column counted
/// out from the middle either way, so that quarries mirrored across the
/// middle are coloured alike.
fn mirrored(k: u64) -> u64 {
    ((k >> 32) as i64 - 4096).unsigned_abs() << 32 | (k & 0xffff_ffff)
}

/// The middles of the cells of a flat outline's box, x fastest, as
/// [`Cell::over`] places them, each given its part by `part`.
fn outline_roles(flat: Flat, part: impl Fn(DVec3) -> u8) -> Vec<u8> {
    let nu = (flat.max[0] - flat.min[0]).max(0) as usize;
    let nv = (flat.max[1] - flat.min[1]).max(0) as usize;
    (0..nu * nv).map(|i| part(DVec3::new((flat.min[0] + (i % nu) as i32) as f64 + 0.5, (flat.min[1] + (i / nu) as i32) as f64 + 0.5, 0.0))).collect()
}

/// A flat outline pushed through a depth as a window: each cell of the
/// outline given its part by `roles` (see [`outline_roles`]) and fitted
/// against the window's `wall`, the outline. The frame (part [`FRAME`]) is
/// the whole depth, and the glass, in any other part, the middle slice of
/// it or the middle two of an even depth, so that the frame stands proud
/// of the glass on both faces. The cells' shapes do not depend on their
/// parts: every cell is fitted against the outline alone, so a stained
/// window's outline is the plain window's whatever its colours.
fn windowed(spec: &Spec, axis: usize, flat: Flat, wall: &impl Fn(DVec3) -> f64, roles: &[u8]) -> Option<Laid> {
    let depth = flat.depth.max(1);
    let thick = if depth % 2 == 1 { 1 } else { 2.min(depth) };
    let from = (depth - thick) / 2;
    let faces = faces(spec);
    // (in a slice that stands proud of the glass, a cell that is not frame is empty)
    pushed(axis, flat, spec.most_cells, |i, cell| (roles[i], cell.against(wall, faces)), |(role, choice), w| {
        let glass_slice = (from..from + thick).contains(&(w as i32));
        if glass_slice || *role == FRAME { choice.map(|c| (c, *role)) } else { None }
    })
}

/// The parts of a stained flat window's outline cells (see
/// [`outline_roles`]): its frame where `face` says a cell is not on the
/// face, and on the face a [`stained::Picture`] of `subject`, lead round
/// each of its pieces. A picture is drawn by [`stained::paint`]; coloured
/// pieces are the patches of one `key` (from a cell's middle), each
/// coloured `colour` of its key.
///
/// Striped (`stripes`, its direction), the pieces are stripes a piece and a
/// lead apart, counted from the middle of the outline's box across and from
/// its bottom up (see [`stained::stripe`]), each its colour of the seed's
/// order, and `key` and `colour` are not asked.
fn stained_roles(glass: Glass, flat: Flat, subject: Subject, stripes: Option<Direction>, outline: stained::Outline, face: impl Fn(DVec3) -> bool, key: impl Fn(DVec3) -> u64, colour: impl Fn(u64) -> u8) -> Vec<u8> {
    let nu = (flat.max[0] - flat.min[0]).max(0) as usize;
    let nv = (flat.max[1] - flat.min[1]).max(0) as usize;
    let middle = |i: usize| DVec3::new((flat.min[0] + (i % nu) as i32) as f64 + 0.5, (flat.min[1] + (i / nu) as i32) as f64 + 0.5, 0.0);
    let inside: Vec<bool> = (0..nu * nv).map(|i| face(middle(i))).collect();
    let picture = if stained::PICTURES.contains(&subject) {
        stained::paint(subject, &stained::Canvas { w: nu, h: nv, inside, outline }, glass.seed, glass.piece, glass.border)
    } else if let Some(direction) = stripes {
        // (from the middle of the box across, and from its bottom, inside the cell of room `spec::planar` leaves)
        let origin = DVec2::new((flat.min[0] + flat.max[0]) as f64 / 2.0, (flat.min[1] + 1) as f64);
        let pitch = (glass.piece + glass.lead) as f64;
        let keys: Vec<Option<u64>> = (0..nu * nv).map(|i| inside[i].then(|| { let m = middle(i); stained::stripe(DVec2::new(m.x, m.y) - origin, direction, pitch, glass.seed) as u64 })).collect();
        stained::Picture::of(nu, nv, &keys, |k| stained::stripe_colour(glass.seed, k as i64, glass.colours))
    } else {
        let keys: Vec<Option<u64>> = (0..nu * nv).map(|i| inside[i].then(|| key(middle(i)))).collect();
        stained::Picture::of(nu, nv, &keys, colour)
    };
    let lead = picture.lead(glass.lead);
    (0..nu * nv).map(|i| if lead[i] { FRAME } else { picture.colour_at(i % nu, i / nu).unwrap_or(FRAME) }).collect()
}

/// A circle glazed as a round window, after the user's own: a rim round
/// its edge, a boss at its middle, rings between, and spokes from the
/// boss to the rim with the panes between them (see the module's notes).
///
/// The circle is the flat outline `spec::planar` made of it, a filled disc
/// or a ring, across `axis`, filling `flat`. The window's face is the
/// outline, and its depth the circle's Depth, at least [`LEAST_WINDOW`]:
/// the frame is the whole depth and the pane at the middle of it, as a
/// box's window is.
///
/// The rings are placed as a wall's rails are, from the boss (or a ring's
/// inner edge) to the rim, the glass's height apart. The spokes are posts,
/// a cross of four at the least, and between each pair of rings there are
/// as many as keep the panes about the glass's width round their outer
/// edge, doubled as often as that needs from the ring inside: so every
/// spoke runs on from the ring where it starts out to the rim, as a rose
/// window's tracery does, and the panes near the middle are not slivers.
///
/// In a slice of the depth that is the pane's, a cell is frame or glass by
/// its middle (see [`Cell::told`]); in a slice that stands proud of the
/// pane, it is frame or nothing. The rings and spokes run at every angle to
/// the grid, and their sides are steps of whole cells. The window's
/// outline, the outer edge of its rim (and the inner edge of a ring's), is
/// fitted with sloped shapes ([`Faces::Sloped`]), as the ring of the
/// user's round window is laid with wedges.
///
/// Stained, the rim is the frame, a lead's width and at least
/// [`CURVED_FRAME`] (it runs at every angle), so the window's outline is the
/// plain window's cell for cell; inside it the face is a picture where the
/// window is large enough (see [`subject_for`]), and otherwise coloured
/// pieces in rings and spokes as a rose window's, a boss at the middle, each
/// ring's pieces in two colours in turn. The lead between them is drawn
/// round each piece (see [`stained::Picture::lead`]), so a lead of 1 holds
/// at every angle, where a bar of 1 does not.
fn circle(spec: &Spec, glass: Glass, region: &Region, axis: usize, flat: Flat, face: Option<Subject>) -> Option<Laid> {
    let (ua, va) = plane_axes(axis);
    let middle = *spec.points.first()?;
    let (post, rail) = (glass.post.max(CURVED_FRAME) as f64, glass.rail.max(CURVED_FRAME) as f64);
    // The middle as the outline has it. A band an even number of cells
    // wide is laid half a cell over towards the low side of both axes
    // (`spec::planar`), which no setting says: so the middle is whichever
    // of the point and the point moved so is the one the outline is the
    // mirror image of itself about.
    let point = DVec2::new(middle[ua], middle[va]);
    let reach = spec.radius * 0.7;
    let lopsided = |c: DVec2| (0..8).map(|k| f64::from(k) * std::f64::consts::FRAC_PI_4).map(|a| DVec2::from_angle(a) * reach).map(|d| (region.eval(c + d) - region.eval(c - d)).abs()).sum::<f64>();
    let centre = [point, point - DVec2::splat(0.5)].into_iter().min_by(|a, b| lopsided(*a).total_cmp(&lopsided(*b))).unwrap_or(point);
    // A spoke along an axis of the face is a whole number of cells wide:
    // with its edges half way through a row of cells, the middles of those
    // cells lie on the spoke's edge, and whether each is kept turns on the
    // last digit of a sine (fitted with sloped pieces, as it first was, the
    // spoke had a seam down each side). So a window whose middle is a cell's middle has odd
    // spokes, and one whose middle is a lattice point even ones; a width
    // asked for that is not is made one wider. The user's own round window
    // has spokes one cell wide, about a cell's middle.
    let on_cell = (centre.x - centre.x.floor() - 0.5).abs() < 0.25;
    let post = if (post as i32 % 2 == 1) == on_cell { post } else { post + 1.0 };
    // an ellipse as the circle of its shorter radius, squashed to it
    let stretch = DVec2::new(spec.stretch[ua], spec.stretch[va]).max(DVec2::splat(0.05));
    let squash = DVec2::splat(stretch.min_element()) / stretch;
    let radius = spec.radius * stretch.min_element();
    let filled = matches!(region, Region::Fill(_));
    // the glazed part: from the boss (a disc) or the ring's inside edge, to its outside edge
    let boss = if filled { post.max(2.0) } else { 0.0 };
    let (inner, outer) = if filled { (boss, radius) } else { ((radius - spec.thick / 2.0).max(0.0), radius + spec.thick / 2.0) };
    let rings: Vec<f64> = middles(outer - inner, rail, glass.height as f64).into_iter().map(|m| inner + m).collect();
    // spokes between each ring and the next: a cross at the least, doubled to keep the panes about their width
    let mut spokes = Vec::with_capacity(rings.len());
    let mut count = 4usize;
    for k in 0..rings.len().saturating_sub(1) {
        // (doubled while the panes round the outside of this band would still be three quarters of their width or more)
        let round = std::f64::consts::TAU * rings[k + 1];
        while round / (2 * count) as f64 >= 0.75 * (glass.width as f64 + post) && count < 1024 {
            count *= 2;
        }
        spokes.push(count);
    }
    // How far a place is outside every bar. Measured from the middle and
    // not from the outline, whose edge is a polygon a little off the
    // circle; and the angle is taken in the quarter of the face the place
    // is in, folded over both axes: the spokes are a multiple of four from
    // the first axis, so this is the same, and a place and its mirror image
    // are then the same numbers to the last digit, where an angle measured
    // round the whole circle is not.
    let bar = |p: DVec3| {
        let q = ((DVec2::new(p.x, p.y) - centre) * squash).abs();
        let r = q.length();
        // the rim, round the window's edge (inside and out, for a ring), and the boss
        let mut nearest = (outer - r).min(if filled { f64::INFINITY } else { r - inner }) - rail;
        nearest = nearest.min(r - boss);
        nearest = nearest.min(from_nearest(&rings, r) - rail / 2.0);
        // the spokes of the band of rings the place is in
        let band = rings.partition_point(|m| *m <= r);
        if let Some(&count) = band.checked_sub(1).and_then(|b| spokes.get(b)) {
            let step = std::f64::consts::TAU / count as f64;
            let angle = q.y.atan2(q.x);
            let off = angle - (angle / step).round() * step;
            nearest = nearest.min(r * off.sin().abs() - post / 2.0);
        }
        nearest
    };
    // The outline pushed out by a little: a disc about a cell's middle with
    // a whole radius has its edge through the middle of the end cells of
    // the row at each of its four ends, and those cells, exactly half full,
    // were left out, a notch in the rim at each end. At 0.15 of a cell (the
    // least of `fit_round`'s swells, for the same reason) their middles are
    // inside and they are kept, as the plain disc keeps them.
    const SWELL: f64 = 0.15;
    let wall = |p: DVec3| region.eval(DVec2::new(p.x, p.y)) - SWELL;
    let roles = match face {
        None => outline_roles(flat, |p| plain(bar(p) > 0.0)),
        Some(subject) => {
            let rim = glass.lead.max(CURVED_FRAME) as f64;
            let polar = |p: DVec3| {
                let q = (DVec2::new(p.x, p.y) - centre) * squash;
                (q.length(), q.y.atan2(q.x).rem_euclid(std::f64::consts::TAU))
            };
            let rimmed = |p: DVec3| {
                let r = polar(p).0;
                (outer - r).min(if filled { f64::INFINITY } else { r - inner }) - rim <= 0.0
            };
            // rings a piece and a lead apart from the boss (or the ring's inner rim) to the rim, and in each as many spokes as a round window's
            let (from, to) = if filled { (glass.piece as f64 / 2.0, outer - rim) } else { (inner + rim, outer - rim) };
            let pitch = (glass.piece + glass.lead) as f64;
            let count = ((to - from) / pitch).round().max(1.0) as usize;
            let edges: Vec<f64> = (0..=count).map(|k| from + (to - from) * k as f64 / count as f64).collect();
            let mut spokes = Vec::with_capacity(count);
            let mut n = 4u64;
            for k in 0..count {
                while std::f64::consts::TAU * edges[k + 1] / (2 * n) as f64 >= 0.75 * pitch && n < 1024 {
                    n *= 2;
                }
                spokes.push(n);
            }
            let key = |p: DVec3| {
                let (r, angle) = polar(p);
                if r < from {
                    return 0;
                }
                let band = edges.partition_point(|e| *e <= r).clamp(1, count);
                let n = spokes[band - 1];
                (band as u64) << 32 | ((angle / std::f64::consts::TAU * n as f64).floor() as u64).min(n - 1)
            };
            // (each ring in two colours in turn round it, and the boss and the rings in colours counted on from one the seed chooses, so that no two next to each other are alike while there are three colours or more)
            let first = stained::mix(glass.seed, 0x705e);
            let colour = |k: u64| 1 + ((first + ((k >> 32) << 1 | (k & 1))) % glass.colours as u64) as u8;
            stained_roles(glass, flat, subject, stripes_of(spec), stained::Outline::Round, |p| region.eval(DVec2::new(p.x, p.y)) < 0.0 && !rimmed(p), key, colour)
        }
    };
    windowed(spec, axis, flat, &wall, &roles)
}

/// A spline's filled outline glazed as a window: its edge a rim, a rail's
/// width (at least [`CURVED_FRAME`], since it runs at every angle), and
/// across the opening posts and rails as a box's face has them, posts the
/// pane's width apart and rails its height, from the middle of the
/// outline's box so that a symmetric outline is glazed symmetrically. The
/// frame is the window's whole depth, at least [`LEAST_WINDOW`], and the
/// pane at the middle of it, as a round window's is; the outline's own
/// edge is fitted with sloped shapes.
///
/// It is the arched window's glazing without an arch's head and springing,
/// which an outline drawn freely does not have. Stained, the rim is the
/// frame and the opening the face: a picture where it is large enough, and
/// otherwise a grid of quarries coloured as their own mirror image across
/// the outline's middle.
fn outline(spec: &Spec, glass: Glass, fill: &Fill, axis: usize, flat: Flat, face: Option<Subject>) -> Option<Laid> {
    // (the outline's own box: `spec::planar`'s, less its cell of room on each side)
    let (left, right) = ((flat.min[0] + 1) as f64, (flat.max[0] - 1) as f64);
    let (bottom, top) = ((flat.min[1] + 1) as f64, (flat.max[1] - 1) as f64);
    let middle = (left + right) / 2.0;
    const SWELL: f64 = 0.15;
    let wall = |p: DVec3| fill.eval(DVec2::new(p.x, p.y)) - SWELL;
    let roles = match face {
        None => {
            let (post, rail) = (glass.post.max(LEAST_FRAME) as f64, glass.rail.max(LEAST_FRAME) as f64);
            let rim = glass.rail.max(CURVED_FRAME) as f64;
            let posts: Vec<f64> = middles(right - left, post, glass.width as f64).into_iter().map(|m| left + m).collect();
            let rails: Vec<f64> = middles(top - bottom, rail, glass.height as f64).into_iter().map(|m| bottom + m).collect();
            let bar = |p: DVec3| (fill.eval(DVec2::new(p.x, p.y)) + rim).min(from_nearest(&posts, p.x) - post / 2.0).min(from_nearest(&rails, p.y) - rail / 2.0);
            outline_roles(flat, |p| plain(bar(p) > 0.0))
        }
        Some(subject) => {
            let rim = glass.lead.max(CURVED_FRAME) as f64;
            let pitch = (glass.piece + glass.lead) as f64;
            let key = |p: DVec3| quarry(p, middle, bottom, pitch);
            stained_roles(glass, flat, subject, stripes_of(spec), stained::Outline::Free, |p| fill.eval(DVec2::new(p.x, p.y)) < -rim, key, |k| stained::piece_colour(glass.seed, mirrored(k), glass.colours))
        }
    };
    windowed(spec, axis, flat, &wall, &roles)
}

/// A dome's solids: its wall, its sheet of glass and its bars, as
/// distance functions, in one place for the fitting and for measuring it.
struct Dome {
    middle: DVec3,
    radii: DVec3,
    /// the flat cuts, on lattice planes
    lo: f64,
    hi: f64,
    wall: f64,
    post: f64,
    rail: f64,
    half_pane: f64,
    squash: DVec3,
    tiling: tiling::Tiling,
}

impl Dome {
    fn new(spec: &Spec, glass: Glass) -> Option<Dome> {
        let middle = *spec.points.first()?;
        let radii = spec.stretch.max(DVec3::splat(0.05)) * spec.radius;
        let shortest = radii.min_element();
        // (the flat cuts on lattice planes, as the plain dome's are: a cut through the middle of a row of cells goes to the face above it; see `fit_round`)
        let plane = |z: f64| (z + 0.5).floor();
        let (lo, hi) = spec.cut.map_or((f64::NEG_INFINITY, f64::INFINITY), |(lo, hi)| (plane(middle.z + lo), plane(middle.z + hi)));
        let wall = spec.thick.clamp(1.0, shortest);
        let post = glass.post.max(CURVED_FRAME) as f64;
        Some(Dome { middle, radii, lo, hi, wall, post, rail: glass.rail as f64, half_pane: (CURVED_PANE / 2.0).min(wall / 2.0), squash: DVec3::splat(shortest) / radii, tiling: tiling::Tiling::new(shortest, glass.width, post, glass.corners) })
    }

    /// How far outside the ellipsoid of radii `r` the place `q` (from the
    /// middle) is, never more than it really is.
    fn outside(q: DVec3, r: DVec3) -> f64 {
        if r.min_element() > 0.0 { ((q / r).length() - 1.0) * r.min_element() } else { f64::INFINITY }
    }

    /// The wall: the shell `wall` through inside the surface, cut flat.
    fn full(&self, p: DVec3) -> f64 {
        let q = p - self.middle;
        Dome::outside(q, self.radii).max(-Dome::outside(q, self.radii - self.wall)).max(self.lo - p.z).max(p.z - self.hi)
    }

    /// The glass: a sheet at the middle of the wall.
    fn sheet(&self, p: DVec3) -> f64 {
        self.full(p).max(Dome::outside(p - self.middle, self.radii - self.wall / 2.0).abs() - self.half_pane)
    }

    /// The rim: within a rail of a flat cut. A horizontal band, so its cells are whole.
    fn rim(&self, p: DVec3) -> f64 {
        (p.z - self.lo - self.rail).min(self.hi - self.rail - p.z)
    }

    /// How far outside every bar a place is.
    fn bar(&self, p: DVec3) -> f64 {
        (self.tiling.distance((p - self.middle) * self.squash) - self.post / 2.0).min(self.rim(p))
    }
}

/// A sphere, a dome or a segment glazed (see the module's notes).
///
/// The wall is the shell `thick` through inside the sphere's surface,
/// whether the sphere is solid or hollow: glass is a wall, and a solid
/// ball with a glass skin would be a ball. The bars are posts, strips of
/// the whole wall within half a post of an edge of the tiling, and a pane
/// is the sheet [`CURVED_PANE`] thick at the middle of the wall between.
/// The flat face of a dome or a segment has a rail along its rim, as a
/// greenhouse dome stands on a ring. Each cell is frame, glass or nothing
/// by its middle (see [`Cell::told`]), so the dome is cubes alone: a bar's
/// sides and the wall's faces are steps of whole cells.
///
/// An ellipsoid is laid out as the sphere of its shortest radius squashed
/// to it, so its bars are wider along its longer axes, in proportion.
fn sphere(spec: &Spec, glass: Glass, threads: Threads) -> Option<Laid> {
    let dome = Dome::new(spec, glass)?;
    let (radii, middle) = (dome.radii, dome.middle);
    let mut low = (middle - radii).floor().to_array().map(|v| v as i32);
    let mut high = (middle + radii).ceil().to_array().map(|v| v as i32);
    if dome.lo.is_finite() {
        low[2] = low[2].max(dome.lo.floor() as i32);
    }
    if dome.hi.is_finite() {
        high[2] = high[2].min(dome.hi.ceil() as i32);
    }
    let n = [0, 1, 2].map(|k| (high[k] - low[k]).max(0) as usize);
    // (made first: a box too large to keep is refused before any of it is fitted)
    let mut laid = Laid::new(low, n, spec.most_cells)?;
    let (full, sheet) = (|p: DVec3| dome.full(p), |p: DVec3| dome.sheet(p));
    // A layer at a time on as many threads as are worth it: each cell
    // depends on nothing but itself, and the layers come back in order.
    let layers = threads.map(n[2], (8_000 / (n[0] * n[1]).max(1)).max(1), |z| {
        let mut cells = Vec::new();
        for y in 0..n[1] {
            for x in 0..n[0] {
                let cell = Cell::at(DVec3::new((low[0] + x as i32) as f64, (low[1] + y as i32) as f64, (low[2] + z as i32) as f64));
                // (the wall's own distance first: most of the box is far from it)
                if full(cell.middle) > CELL_REACH {
                    continue;
                }
                if let Some((choice, pane)) = cell.told(&full, &sheet, &|p| dome.bar(p), Faces::Cubes) {
                    cells.push((x + n[0] * y, choice, pane));
                }
            }
        }
        cells
    });
    for (z, cells) in layers.into_iter().enumerate() {
        for (at, choice, pane) in cells {
            laid.put(at + n[0] * n[1] * z, choice, plain(pane));
        }
    }
    if glass.stained() {
        colour_panes(&mut laid, glass, pattern_used(spec) == Pattern::Striped);
    }
    Some(laid)
}

/// A stained dome's panes, each one colour: the plain dome's frame and
/// panes cell for cell, as the user asked ("the exact same algorithm as
/// the glass but would be coloured", 2026-11-19), each pane, a patch of
/// glass cells joined face to face, coloured from the glass's seed by its
/// first cell. A pane is walled off from the next by a bar of whole cells
/// at least [`CURVED_FRAME`] wide, so no two panes are joined face to face.
/// One flood over the glass cells, so a dome of ten thousand bricks takes
/// a few milliseconds more.
///
/// `striped`, the panes are coloured in rings by height: each pane by the
/// height of its middle, in bands a pane and a bar tall, each band its
/// colour of the seed's order (see [`stained::stripe_colour`]). Whole panes
/// coloured, so the dome's frame and panes are its plain ones still. Its
/// Direction is not read: on a dome stripes are rings, as the bands of a
/// geodesic dome's courses run.
fn colour_panes(laid: &mut Laid, glass: Glass, striped: bool) {
    let n = laid.n;
    let strides = [1, n[0], n[0] * n[1]];
    let mut done = vec![false; laid.shape.len()];
    let mut stack = Vec::new();
    let pitch = (glass.width + glass.post.max(CURVED_FRAME)) as f64;
    for start in 0..laid.shape.len() {
        if done[start] || laid.part[start] != PANE || laid.shape[start] == 0 {
            continue;
        }
        // (the pane's cells first, to colour it by the height of its middle where striped)
        let mut pane = Vec::new();
        done[start] = true;
        stack.push(start);
        while let Some(i) = stack.pop() {
            pane.push(i);
            let at = [i % n[0], i / n[0] % n[1], i / (n[0] * n[1])];
            for k in 0..3 {
                for (ok, j) in [(at[k] > 0, i.wrapping_sub(strides[k])), (at[k] + 1 < n[k], i + strides[k])] {
                    if ok && !done[j] && laid.part[j] == PANE && laid.shape[j] != 0 {
                        done[j] = true;
                        stack.push(j);
                    }
                }
            }
        }
        let colour = if striped {
            let height = pane.iter().map(|i| (i / (n[0] * n[1])) as f64 + 0.5).sum::<f64>() / pane.len() as f64;
            stained::stripe_colour(glass.seed, (height / pitch).floor() as i64, glass.colours)
        } else {
            stained::piece_colour(glass.seed, start as u64, glass.colours)
        };
        for i in pane {
            laid.part[i] = colour;
        }
    }
}

pub mod stained;
mod tiling;

#[cfg(test)]
mod tests;
