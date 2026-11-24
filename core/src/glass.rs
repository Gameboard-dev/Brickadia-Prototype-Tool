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
use crate::shapes::{least_unshared, CellBrick, CUBE};
use crate::spec::{plane_axes, Built, Form, Solid, Spec};
use glam::{DVec2, DVec3};
pub use cathedral::{Window, WINDOWS};
pub use palette::{Period, PERIODS};
pub use stained::{Direction, Family, Kind, Pattern, Subject, DIRECTIONS, FAMILIES, KINDS, PATTERNS, PICTURE_FROM, SUBJECTS};

mod settings;
pub use settings::{Glass, GlassTable};
mod forms;
pub use forms::*;
mod rotunda;
use rotunda::*;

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
/// The colour number of a stained window's glass drawn from a picture:
/// each brick of it is its own colour (`spec::Built::tints`), and the
/// form's colour of this number gives only how clear the glass is (its
/// alpha), one setting for the whole picture.
pub const TINTED: u8 = 1;

impl Glass {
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

    /// The colour of a random coloured piece whose place is `key`, in the
    /// glass's period (see [`palette::piece_colour`]).
    pub fn piece_colour(&self, key: u64) -> u8 {
        palette::piece_colour(self.period, self.seed, key, self.colours)
    }

    /// The colour of a piece of a round window's rings whose place is
    /// `key` (its ring in the high half, its piece round the ring in the
    /// low): Mixed, each ring's two colours in turn round it, the rings in
    /// colours counted on from one the seed chooses, so that no two next to
    /// each other are alike while there are three colours or more; in a
    /// period, each ring's two drawn in its shares (see [`forms::circle`]).
    pub fn ring_colour(&self, key: u64) -> u8 {
        let key = (key >> 32) << 1 | (key & 1);
        if self.period == Period::Mixed { 1 + ((stained::mix(self.seed, 0x705e) + key) % self.colours as u64) as u8 } else { self.piece_colour(key) }
    }

    /// The glass with the settings that only colour it, Period, Colours
    /// and Transparency, as glass starts: two glazings alike but for those
    /// are the same bricks in the same places, coloured otherwise (see
    /// [`hue`]). Transparency changes no colour number either: it is the
    /// alpha the editor colours the panes in.
    pub fn uncoloured(self) -> Glass {
        Glass { period: Glass::DEFAULT.period, colours: Glass::DEFAULT.colours, transparency: Glass::DEFAULT.transparency, ..self }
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
    let clear = if CLEARER_AT_HIGHER { intensity.min(10) } else { 10 - intensity.min(10) };
    alpha_clear(clear as i32)
}

/// An alpha of glass `clear` tenths of the way to clear (0 to 10, see
/// [`tenths_clear`]), which [`tenths_clear`] takes back to `clear`: the
/// alpha every pane of a glazed form is coloured in for its
/// [`Glass::transparency`]. Never 255, which would be plastic.
pub fn alpha_clear(clear: i32) -> u8 {
    (255 - (clear.clamp(0, 10) as u32 * 255 + 5) / 10).min(254) as u8
}

/// How see-through a window's glass starts, [`Glass::transparency`]: 5,
/// half way between glass not seen through and wholly clear. The panes
/// were eight tenths clear, the alpha 51 their colour started at, which
/// the user found too clear in the game (2026-11-23: "they are too
/// transparent for the game right now"). One number, to change once it
/// has been seen in the game.
pub const USUAL_TRANSPARENCY: i32 = 5;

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
///
/// With its bricks, the hue of each cell, for `spec::build_at` to give
/// each brick its own once they are joined (see [`hue`]); `None` where a
/// change of colour alone must build it again.
pub(crate) fn fit(spec: &Spec, solid: &Solid, path: &[DVec3], threads: Threads) -> Option<(Built, Option<hue::Tinting>)> {
    let laid = lay(spec, solid, threads)?;
    let (mut built, tinting) = laid.finish(faces(spec) != Faces::Cubes, spec.max_ext.max(1) as usize, threads);
    built.path = path.to_vec();
    Some((built, tinting))
}

/// A cell's part with the hue it follows (see [`hue`]).
type Tint = (u8, hue::Hue);

/// A part no colour setting changes: the frame, the lead, a plain pane.
fn fixed(part: u8) -> Tint {
    (part, hue::Hue::Fixed)
}

/// Glass of `hue`, in the colour `glass` gives it.
fn hued(glass: &Glass, hue: hue::Hue) -> Tint {
    (hue.colour(glass, &[]).unwrap_or(FRAME), hue)
}

/// The cells of a glazed form, fitted and told frame or glass (see [`fit`]).
fn lay(spec: &Spec, solid: &Solid, threads: Threads) -> Option<Laid> {
    let glass = spec.glass?.clamped();
    let flat = |min: &[i32; 2], max: &[i32; 2], w0: &i32, depth: &i32| Flat { min: *min, max: *max, w0: *w0, depth: *depth };
    let face = face(spec, solid);
    match (spec.form, solid) {
        (Form::Sphere, _) => sphere(spec, glass, threads),
        (Form::Arch(_) | Form::Spline | Form::Bezier, Solid::Flat { region: region @ (Region::Stroke(stroke) | Region::Legs { band: stroke, .. }), axis, min, max, w0, depth }) => arch(spec, glass, region, stroke, *axis, flat(min, max, w0, depth)),
        (Form::Arch(_), Solid::Flat { region: Region::Both(stroke, fill), axis, min, max, w0, depth }) => window(spec, glass, stroke, fill, *axis, flat(min, max, w0, depth), face, crate::spec::window_opening(spec), threads),
        (Form::Spline | Form::Bezier, Solid::Flat { region: Region::Fill(fill), axis, min, max, w0, depth }) => outline(spec, glass, fill, *axis, flat(min, max, w0, depth), face, threads),
        (Form::Circle, Solid::Flat { min, max, w0, depth, .. }) if crate::rotunda::round_house(spec) => round_house(spec, glass, flat(min, max, w0, depth), threads),
        (Form::Circle, Solid::Flat { region, axis, min, max, w0, depth }) => circle(spec, glass, region, *axis, flat(min, max, w0, depth), face, threads),
        (Form::Cube, _) if spec.pulls.is_empty() => cube(spec, glass, threads),
        _ => None,
    }
}

/// What a stained form's flat face is drawn as: a picture (which of them)
/// or coloured pieces; `None` for plain glass. Chosen from the form alone,
/// by [`subject_for`], so that the panel's [`settle`] and the build agree;
/// with how many microbricks across the face is (0 where it has no flat
/// face), which a rose's rings are chosen by.
fn face(spec: &Spec, solid: &Solid) -> Option<(Subject, i32)> {
    let glass = spec.glass.filter(Glass::stained)?;
    let across = across(spec, Some(solid));
    Some((subject_of(spec, glass, across), across.unwrap_or(0)))
}

/// [`subject_for`], with a subject drawn from a picture (Generated or
/// Image) drawn wherever the form has a flat face and a picture to draw
/// it from, at any size: a face smaller than the picture keeps all its
/// shapes at ([`picture_needs`]) is drawn coarser, and [`picture_notice`]
/// says so (the user, 2026-11-23: "Why not let lower microbricks across
/// load the picture regardless and just load it at reduced resolution").
/// Without a picture it is coloured pieces, which the panel says (no
/// setting is changed: the picture is still to come).
fn subject_of(spec: &Spec, glass: Glass, across: Option<i32>) -> Subject {
    if glass.subject.from_picture() {
        return if across.is_some() && spec.picture.drawable().is_some() { glass.subject } else { Subject::Geometric };
    }
    subject_for(glass, across)
}

/// The least size across a stained form's face keeps all of its picture's
/// shapes at (see [`pictorial::least_across`]), at the face's own
/// proportions, where it is known; `None` where it has no picture or no
/// flat face, or while it is being found on a thread of its own
/// ([`pictorial::least_behind`]), so that asking never holds up a build.
pub fn picture_needs(spec: &Spec) -> Option<i32> {
    pictorial::least_behind(spec.picture.source.as_ref().filter(|s| s.drawable())?, face_box(spec)?)
}

/// What a stained window drawn from a picture smaller than the picture
/// keeps all its shapes at says, in the three parts the user asked of a
/// note (2026-11-19 and 2026-11-23): the issue, what it means, and the
/// control and value that give the full picture. `None` where the window
/// is that large, has no picture, or the size is still being found (see
/// [`picture_needs`]). Nothing is set: the window is drawn from its
/// picture all the same, coarser.
pub fn picture_notice(spec: &Spec) -> Option<String> {
    spec.glass.filter(|g| g.stained() && g.subject.from_picture())?;
    let across = across(spec, None)?;
    let need = picture_needs(spec)?;
    if across >= need {
        return None;
    }
    let set = grown_to(spec, need, |x| x >= need).unwrap_or_else(|| "Make the window larger".to_string());
    Some(format!("This window is {across} across; the picture keeps all its shapes from {need} across, so finer shapes and lines merge. {set} for the full picture."))
}

/// The outline of a stained form's flat face, as the generator is asked to
/// fill it (see [`pictorial::full_prompt`]).
pub fn picture_shape(spec: &Spec) -> pictorial::Shape {
    match spec.form {
        Form::Circle => pictorial::Shape::Round,
        Form::Arch(_) => pictorial::Shape::Arched,
        _ => pictorial::Shape::Rectangular,
    }
}

/// The box of a stained form's flat face, in cells across and up, as a
/// picture is laid on it (see [`pictorial::view`]); `None` where it has no
/// flat face. A round window's and an arched window's are the box of
/// their outline less the cell of room `spec::planar` leaves on each side;
/// a box's, its face with the most room (one window: the face across its
/// shortest length), inside its walls.
pub fn face_box(spec: &Spec) -> Option<[i32; 2]> {
    match spec.form {
        Form::Cube => {
            let spec = spec.snapped();
            let middle = *spec.points.first()?;
            let len = crate::spec::cube_sides(&spec, middle).map(|(lo, hi)| (hi - lo) as i32);
            let room = has_room(&spec, len);
            let opening = if room { len.map(|l| l - 2 * box_wall(&spec)) } else { len };
            let through = if room { (0..3).max_by_key(|&k| opening[(k + 1) % 3].min(opening[(k + 2) % 3]))? } else { (0..3).rev().min_by_key(|&k| len[k]).unwrap_or(2) };
            let (a, b) = crate::spec::plane_axes(through);
            Some([opening[a], opening[b]])
        }
        Form::Circle if crate::rotunda::round_house(spec) => None,
        Form::Circle | Form::Arch(_) | Form::Spline | Form::Bezier if spec.fill && !spec.tube && !spec.hedged() => match crate::spec::solid_of(&spec.snapped()).ok()? {
            Solid::Flat { region: Region::Fill(_) | Region::Both(..), min, max, .. } => Some([max[0] - min[0] - 2, max[1] - min[1] - 2]),
            _ => None,
        },
        _ => None,
    }
}

/// How a stained form's picture lies on its face (see
/// [`pictorial::view`]), for the panel and MCP to say what it needs:
/// `None` for a form not drawn from a picture or with none yet.
pub fn picture_view(spec: &Spec) -> Option<pictorial::View> {
    let glass = spec.glass.filter(|g| g.stained() && g.subject.from_picture())?;
    let _ = glass;
    Some(pictorial::view(spec.picture.drawable()?, face_box(spec)?))
}

/// The subject a stained form is drawn in, from what is asked and how many
/// microbricks across its face is (`None` where it has no flat face to
/// carry a picture): a picture asked for on a face large enough for one,
/// or the cathedral rose or coloured pieces, as the seed chooses, where Any is
/// asked; and coloured pieces anywhere else. [`settle`] sets a picture
/// asked for where none can be to Geometric before the form is built, and
/// says why.
fn subject_for(glass: Glass, across: Option<i32>) -> Subject {
    let room = across.is_some_and(|a| a >= PICTURE_FROM);
    match glass.subject {
        _ if !room => Subject::Geometric,
        Subject::Any => [Subject::Cathedral, Subject::Geometric][(stained::mix(glass.seed, 0x5b1e) % 2) as usize],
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
        // (a round greenhouse has no flat face: its walls and roof are a dome's)
        Form::Circle if crate::rotunda::round_house(spec) => None,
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
                Solid::Flat { region: Region::Fill(_), min, max, .. } => Some((max[0] - min[0]).min(max[1] - min[1]) - 2),
                // (less the room the box has for the band's outer half, on each side and above: see `spec::band_room`)
                Solid::Flat { region: Region::Both(..), min, max, .. } => {
                    let room = crate::spec::band_room(&spec.snapped());
                    Some((max[0] - min[0] - 2 * room).min(max[1] - min[1] - room) - 2)
                }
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
    Some(subject_of(spec, glass, across(spec, None)))
}

/// The outline a glazed form's picture is drawn on, for its rose.
fn outline_of(spec: &Spec) -> stained::Outline {
    match spec.form {
        Form::Circle => stained::Outline::Round,
        Form::Arch(_) => stained::Outline::Arched,
        Form::Cube => stained::Outline::Square,
        _ => stained::Outline::Free,
    }
}

/// The rose a Floral stained form is built with, at its size: its layout
/// (see [`rose::layout`]); `None` where no rose is drawn. On a box, the
/// largest face's.
pub fn rose_used(spec: &Spec) -> Option<rose::Layout> {
    let glass = spec.glass?.clamped();
    let size = across(spec, None)?;
    (subject_used(spec)? == Subject::Floral).then(|| rose::layout(stained::rose_reach(outline_of(spec), size, glass.lead, glass.border)))
}

/// What a stained form's picture leaves out at its size, and from what
/// size it has it all; `None` where it is drawn whole. A rose has fewer
/// rings and spokes than its preset on a smaller window (see [`rose`]), and
/// a grisaille no scroll of foliage on a small round window (see
/// [`grisaille`]): not a fallback, since what was chosen is built as far as
/// the window has room, but said all the same, as the user asked of
/// "simpler layouts" below the smallest sizes (2026-11-20).
pub fn detail_note(spec: &Spec) -> Option<String> {
    let glass = spec.glass?.clamped();
    let size = across(spec, None)?;
    let outline = outline_of(spec);
    let face = if spec.form == Form::Cube { "its largest face is" } else { "the window is" };
    if subject_used(spec)? == Subject::Cathedral {
        // (the user, 2026-11-23: a note says the issue, what it means, and exactly which control to set to what; the parts left out, named in the tracery's own words, are for the tooltip: see `detail_more`)
        let (_, from) = cathedral_left_out(spec)?;
        let small = if spec.form == Form::Cube { "This box's largest face is" } else { "This window is" };
        let fix = match from.and_then(|from| grown_to(spec, from, |s| cathedral_left_out_at(spec, s).is_empty())) {
            Some(fix) => format!("{fix} to have them all."),
            None => "No size it can be built at has them all.".to_string(),
        };
        return Some(format!("{small} too small for the whole cathedral rose, so some of its smallest details are left out. {fix}"));
    }
    if subject_used(spec)? == Subject::Grisaille {
        if grisaille::has_scroll(outline, size, glass.lead, glass.piece) {
            return None;
        }
        let from = (size..size + 4000).find(|&s| grisaille::has_scroll(outline, s, glass.lead, glass.piece))?;
        return Some(format!("The grisaille has no room for its scroll of foliage here, only its quarries, its boss and its fillet: {face} {size} microbricks across. It has its scroll from {from} across."));
    }
    let laid = rose_used(spec)?;
    let full = rose::full_from();
    let measured = rose::SPOKES;
    if laid.spokes() == measured {
        return None;
    }
    let list = |v: &[u32]| v.iter().map(|n| n.to_string()).collect::<Vec<_>>().join(", ");
    let whole = (size..size + 4000).find(|&s| stained::rose_reach(outline, s, glass.lead, glass.border) >= full as f64).unwrap_or(size);
    Some(format!("The Floral rose has rings of {} compartments here, where it was measured with {}: {face} {size} microbricks across, and a compartment needs {} round its inner edge. It has them all from {whole} across.", list(&laid.spokes()), list(&measured), rose::LEAST_ARC))
}

/// What a cathedral rose leaves out at the size `s` across its window,
/// as phrases for the tooltip: the plan its glass is drawn from (see
/// [`cathedral::plan`]), so that what is said is what is built.
fn cathedral_left_out_at(spec: &Spec, s: i32) -> Vec<&'static str> {
    let Some(glass) = spec.glass.map(|g| g.clamped()) else { return Vec::new() };
    // (a tall arch's rose is in its tracery's first roundel, not as wide as the arch; a thick window's stone is
    // half a cell wider each side for each order past the first: as `cathedral::draw` has them)
    let radius = match arch_head(spec) {
        Some(rise) if glass.window == cathedral::Window::Lancets => cathedral::arch_rose(s as f64 / 2.0, rise * s as f64 / 2.0, glass.lower_arches),
        _ => cathedral::reach(outline_of(spec), s, glass.lead),
    };
    let stone = cathedral::stone(glass.lead) + (forms::orders(spec.depth) - 1) as f64;
    cathedral::plan(&cathedral::Design::of(glass.seed), radius, stone).missing
}

/// Whether `spec` is a Cathedral arched window with tracery, a rose over
/// lancets, where [`Glass::lower_arches`] is read and the panel shows it.
pub fn has_tracery(spec: &Spec) -> bool {
    subject_used(spec) == Some(Subject::Cathedral) && spec.glass.is_some_and(|g| g.window == cathedral::Window::Lancets) && arch_head(spec).is_some()
}

/// A filled arch tall enough for a Cathedral's tracery, more than 2.2
/// half widths from its feet to its top as `cathedral::draw` asks: its
/// head's rise in half widths (a round head's 1).
fn arch_head(spec: &Spec) -> Option<f64> {
    let Form::Arch(kind) = spec.form else { return None };
    let legs = spec.legs?;
    let (a, b) = (spec.points.first()?, spec.points.last()?);
    let half = ((b.x - a.x).abs() / 2.0).max(1.0);
    let rise = if kind == crate::curves::ArchType::Round { half } else { spec.rise.unwrap_or(half) };
    ((a.z.min(b.z) - legs.ground + rise) / half > 2.2).then_some(rise / half)
}

/// What a cathedral rose leaves out at its window's size, and the size
/// across from which it has it all (`None` where no size up to 4000 more
/// does); `None` where it is not a cathedral rose or has it all.
fn cathedral_left_out(spec: &Spec) -> Option<(Vec<&'static str>, Option<i32>)> {
    (subject_used(spec)? == Subject::Cathedral).then_some(())?;
    let size = across(spec, None)?;
    let missing = cathedral_left_out_at(spec, size);
    if missing.is_empty() {
        return None;
    }
    Some((missing, (size..size + 4000).find(|&s| cathedral_left_out_at(spec, s).is_empty())))
}

/// The long part of a stained form's [`detail_note`], for the tooltip of
/// the line that shows it: a cathedral rose's parts left out at this size,
/// and why. Kept out of the note itself, which says only the issue, what
/// it means and what to set (the user, 2026-11-23). `None` where there is
/// nothing more to say.
pub fn detail_more(spec: &Spec) -> Option<String> {
    let (missing, _) = cathedral_left_out(spec)?;
    let list = match missing.split_last() {
        Some((last, rest)) if !rest.is_empty() => format!("{} and {last}", rest.join(", ")),
        _ => missing.join(""),
    };
    Some(format!("Left out at this size: {list}. Each piece of glass needs {} microbricks across inside its stone or lead, and these have less room.", cathedral::LEAST_OPENING))
}

/// How to make a glazed form's face large enough that `ok` holds of it,
/// said as the control the player moves and the value to set: "Set Radius
/// to 144 or more" for a round window, two of a box's "Size along"
/// sliders, and for an arch or a spline, whose size has no slider, its
/// dots. `from` is the least size across [`across`] that is `ok`; each
/// value is found by measuring the face at it with [`across`], the measure
/// the note was decided on, so that the value given does take the note
/// away. `None` where the form cannot be built that large.
fn grown_to(spec: &Spec, from: i32, ok: impl Fn(i32) -> bool) -> Option<String> {
    let most = crate::spec::MAX_SPAN / 2.0;
    match spec.form {
        Form::Circle => {
            let fits = |r: f64| across(&Spec { radius: r, ..spec.clone() }, None).is_some_and(&ok);
            let size = across(spec, None)?;
            // The face grows with the radius, about twice as fast: a guess
            // in proportion, then halving the half steps between a radius
            // too small and one large enough, finds the least in a dozen
            // builds of the outline, where a walk of half steps from the
            // radius it has would build hundreds.
            let mut low = spec.radius;
            let mut high = ((spec.radius * (from + 2) as f64 / (size + 2).max(1) as f64 * 2.0).ceil() / 2.0).clamp(low + 0.5, most);
            while !fits(high) {
                if high >= most {
                    return None;
                }
                (low, high) = (high, (2.0 * high - spec.radius).min(most));
            }
            while high - low > 0.5 {
                let mid = ((low + high) / 2.0 * 2.0).floor() / 2.0;
                if mid <= low || mid >= high {
                    break;
                }
                if fits(mid) { high = mid } else { low = mid }
            }
            let r = high;
            Some(format!("Set Radius to {r} or more"))
        }
        Form::Cube => {
            // (as the panel's "Size along" sliders set a box's lengths: see `panel` and `spec::Form::Cube`)
            let snapped = spec.snapped();
            let middle = *snapped.points.first()?;
            let len = crate::spec::cube_sides(&snapped, middle).map(|(lo, hi)| hi - lo);
            // the face that grows is that of its two longest sides
            let mut axes = [0, 1, 2];
            axes.sort_by(|&a, &b| len[b].total_cmp(&len[a]).then(a.cmp(&b)));
            let mut pair = [axes[0], axes[1]];
            pair.sort();
            let sized = |n: f64| {
                let mut s = Spec { radius: snapped.radius, ..spec.clone() };
                for k in pair {
                    s.stretch[k] = len[k].max(n) / 2.0 / snapped.radius;
                }
                s
            };
            let n = (len[pair[0]].min(len[pair[1]]).ceil() as i32..=2 * most as i32).find(|&n| across(&sized(n as f64), None).is_some_and(&ok))?;
            const AXES: [&str; 3] = ["X", "Y", "Z"];
            Some(format!("Set Size along {} and Size along {} to {n} or more", AXES[pair[0]], AXES[pair[1]]))
        }
        // An arch's or a spline's size is where its dots are: its face is
        // the outline's box less a cell each side (see [`across`]).
        _ => Some(format!("Drag its dots apart until it is at least {0} by {0} microbricks", from + 2)),
    }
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
    if glass.frame == Bars::Poles {
        glass.frame = Bars::Blocks;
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
    if !glass.stained() || !(stained::PICTURES.contains(&glass.subject) || glass.subject.from_picture()) {
        return;
    }
    let asked = SUBJECTS.iter().find(|s| s.0 == glass.subject).map_or("", |s| s.1);
    // (a generated picture or one from a file is drawn at any size once it has a picture, coarser on a window
    // smaller than the picture keeps all its shapes at, which `picture_notice` says and nothing is set for (the
    // user, 2026-11-23); before it has one, 20 each way for one to be generated; said in the three parts the user
    // asked of a note: the issue, what it means, and the control and value to set)
    let has_picture = glass.subject.from_picture() && spec.picture.drawable().is_some();
    let least = if glass.subject.from_picture() { pictorial::LEAST } else { PICTURE_FROM };
    let note = match across(spec, None) {
        Some(_) if has_picture => return,
        Some(a) if a >= least => return,
        Some(a) if glass.subject.from_picture() => {
            let name = if glass.subject == Subject::Generated { "Generated" } else { "From image" };
            let set = grown_to(spec, least, |x| x >= least).unwrap_or_else(|| "Make the window larger".to_string());
            format!("A picture needs the window {least} or more across; it is {a}, too small for any picture to read, so it is built as coloured pieces and Subject is set to Geometric. {set}, then set Subject to {name} again.")
        }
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
    /// cells are fitted: an arch's and a circle's faces.
    Sloped,
}

/// How a glazed form's own faces are laid: cubes on a sphere, sloped on an
/// arch and a circle. A box's are whole cells either way.
fn faces(spec: &Spec) -> Faces {
    match spec.form {
        Form::Arch(_) | Form::Circle | Form::Spline | Form::Bezier => Faces::Sloped,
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
    fn of(bits: u64, corners: u8) -> Choice {
        let offered = patterns();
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
    fn fitted(&self, f: &impl Fn(DVec3) -> f64) -> Option<Choice> {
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
        Some(Choice::of(bits, corners))
    }

    /// The cell laid against the solid `f` as `faces` says.
    fn against(&self, f: &impl Fn(DVec3) -> f64, faces: Faces) -> Option<Choice> {
        match faces {
            Faces::Cubes => self.kept(f),
            Faces::Sloped => self.fitted(f),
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
    /// for a face drawn from a picture (see `forms::Tinted`): each cell's tone
    /// (`forms::NO_TONE` for none; empty for a form with none), each
    /// tone's colour, and the ramps its slants are laid as, each with its
    /// tone, laid apart from the cells
    tone: Vec<u32>,
    tints: Vec<[u8; 3]>,
    made: Vec<(CellBrick, u32)>,
    inside: u64,
    wrong: u64,
    /// each cell's hue, by its number in `hues`: what a stained form's
    /// colour of glass follows (see [`hue`]); empty while every cell's is
    /// [`hue::Hue::Fixed`], as a plain form's is
    hue: Vec<u32>,
    hues: hue::Hues,
}

impl Laid {
    /// `None` for a box of more than `most` cells ([`Spec::most_cells`]).
    fn new(min: [i32; 3], n: [usize; 3], most: i64) -> Option<Laid> {
        let cells = n[0].checked_mul(n[1])?.checked_mul(n[2])?;
        (cells as i64 <= most).then(|| Laid { min, n, shape: vec![0; cells], part: vec![FRAME; cells], sampled: Vec::new(), tone: Vec::new(), tints: Vec::new(), made: Vec::new(), inside: 0, wrong: 0, hue: Vec::new(), hues: hue::Hues::default() })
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

    /// [`Laid::put`], with the hue the cell's colour follows (see [`hue`]).
    fn put_hued(&mut self, index: usize, choice: Choice, (part, hue): (u8, hue::Hue)) {
        self.put(index, choice, part);
        let number = self.hues.number(hue);
        if number != 0 && self.hue.is_empty() {
            self.hue = vec![0; self.shape.len()];
        }
        if !self.hue.is_empty() {
            self.hue[index] = number;
        }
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
    ///
    /// With the bricks, the hue of each cell (see [`hue`]), where a change
    /// of colour alone may recolour them: checked here, on the cells the
    /// parts are joined from.
    fn finish(mut self, sloped: bool, max_ext: usize, threads: Threads) -> (Built, Option<hue::Tinting>) {
        let n = self.n;
        let mut wrong = self.wrong as i64;
        let mut bricks = Vec::new();
        let mut shades = Vec::new();
        // (each brick's own colour, for glass drawn from a picture: see `TINTED`)
        let tinted = !self.tone.is_empty();
        let mut tints: Vec<Option<[u8; 3]>> = Vec::new();
        if sloped {
            wrong += drop_spikes(&mut self.shape, &self.sampled, n);
            let (stretched, saved) = stretch_ramps(&mut self.shape, &self.sampled, n, max_ext, threads);
            wrong -= saved as i64;
            for brick in stretched {
                let middle = self.index([0, 1, 2].map(|k| brick.min[k] as usize + brick.ext[k] as usize / 2));
                shades.push(self.part[middle]);
                if tinted {
                    tints.push(self.tints.get(self.tone[middle] as usize).copied());
                }
                bricks.push(brick);
            }
        }
        // (a picture's glass, a tone at a time: see `lay_tones`)
        let toned: Vec<bool> = if tinted { self.tone.iter().zip(&self.part).map(|(&t, &p)| t != forms::NO_TONE && p == TINTED).collect() } else { Vec::new() };
        let tinting = hue::Tinting::of(self.min, n, std::mem::take(&mut self.hue), std::mem::take(&mut self.hues), &self.shape, &self.part);
        // (the parts there are, in order: the frame first, as before)
        let mut present = [false; 256];
        for (k, (&mask, &part)) in self.shape.iter().zip(&self.part).enumerate() {
            present[part as usize] |= mask != 0 && !toned.get(k).copied().unwrap_or(false);
        }
        for shade in (0..=255u8).filter(|p| present[*p as usize] || *p == FRAME || *p == PANE) {
            let cells: Vec<u8> = self.shape.iter().zip(&self.part).enumerate().map(|(k, (&mask, &part))| if part == shade && !toned.get(k).copied().unwrap_or(false) { mask } else { 0 }).collect();
            let joined = merge(cells, n, max_ext);
            shades.resize(shades.len() + joined.len(), shade);
            if tinted {
                tints.resize(tints.len() + joined.len(), None);
            }
            bricks.extend(joined);
        }
        if tinted {
            self.lay_tones(&toned, max_ext, &mut bricks, &mut shades, &mut tints);
        }
        for b in &mut bricks {
            for k in 0..3 {
                b.min[k] += self.min[k];
            }
        }
        let per_cell = (K * K * K) as f64;
        (Built { seams: Vec::new(), bricks, solid: self.inside as f64 / per_cell, error: wrong.max(0) as f64 / per_cell, path: Vec::new(), grain: 1, unmeasured: false, shades, tints: None, colours: tints }, tinting)
    }

    /// The cells of a picture's glass (`toned`) and its slants' ramps
    /// (`made`) as bricks, each tone apart: the cells of one tone joined
    /// into the fewest boxes that keep them exactly (`merge`, over the box
    /// of that tone's cells alone, so that a face of ten thousand tones is
    /// not ten thousand passes over the whole), and with its ramps joined
    /// where they run on (`fit_volume::join_alike`, the ramps of one slope
    /// and the cubes under them one long ramp). Each brick is
    /// [`TINTED`], its colour its tone's.
    fn lay_tones(&self, toned: &[bool], max_ext: usize, bricks: &mut Vec<CellBrick>, shades: &mut Vec<u8>, tints: &mut Vec<Option<[u8; 3]>>) {
        let tones = self.tints.len();
        // (the cells of each tone, by a counting sort)
        let mut start = vec![0usize; tones + 1];
        for (k, &t) in self.tone.iter().enumerate() {
            if toned[k] && self.shape[k] != 0 {
                start[t as usize + 1] += 1;
            }
        }
        for t in 0..tones {
            start[t + 1] += start[t];
        }
        let mut at = start.clone();
        let mut cells = vec![0usize; start[tones]];
        for (k, &t) in self.tone.iter().enumerate() {
            if toned[k] && self.shape[k] != 0 {
                cells[at[t as usize]] = k;
                at[t as usize] += 1;
            }
        }
        let mut made: Vec<Vec<CellBrick>> = vec![Vec::new(); tones];
        for (brick, tone) in &self.made {
            made[*tone as usize].push(*brick);
        }
        let place = |k: usize| [k % self.n[0], k / self.n[0] % self.n[1], k / (self.n[0] * self.n[1])];
        for t in 0..tones {
            let own = &cells[start[t]..start[t + 1]];
            let mut laid: Vec<CellBrick> = Vec::new();
            if !own.is_empty() {
                let (mut lo, mut hi) = ([usize::MAX; 3], [0usize; 3]);
                for &k in own {
                    let p = place(k);
                    for a in 0..3 {
                        (lo[a], hi[a]) = (lo[a].min(p[a]), hi[a].max(p[a] + 1));
                    }
                }
                let size = [hi[0] - lo[0], hi[1] - lo[1], hi[2] - lo[2]];
                let mut sub = vec![0u8; size[0] * size[1] * size[2]];
                for &k in own {
                    let p = place(k);
                    sub[(p[0] - lo[0]) + size[0] * ((p[1] - lo[1]) + size[1] * (p[2] - lo[2]))] = self.shape[k];
                }
                for mut b in merge(sub, size, max_ext) {
                    for a in 0..3 {
                        b.min[a] += lo[a] as i32;
                    }
                    laid.push(b);
                }
            }
            if !made[t].is_empty() {
                laid.extend(&made[t]);
                crate::fit_volume::join_alike(&mut laid, &mut Vec::<u8>::new(), max_ext as i32, &mut Vec::new());
            }
            shades.resize(shades.len() + laid.len(), TINTED);
            tints.resize(tints.len() + laid.len(), Some(self.tints[t]));
            bricks.extend(laid);
        }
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
        let (colour, hue) = hued(&glass, if striped {
            let height = pane.iter().map(|i| (i / (n[0] * n[1])) as f64 + 0.5).sum::<f64>() / pane.len() as f64;
            hue::Hue::Stripe { seed: glass.seed, k: (height / pitch).floor() as i64 }
        } else {
            hue::Hue::Piece(start as u64)
        });
        let number = laid.hues.number(hue);
        if laid.hue.is_empty() {
            laid.hue = vec![0; laid.shape.len()];
        }
        for i in pane {
            (laid.part[i], laid.hue[i]) = (colour, number);
        }
    }
}

pub mod cathedral;
pub mod cut;
pub mod front;
pub mod tracery;
mod flower;
pub mod grisaille;
pub mod hue;
pub mod palette;
pub mod pictorial;
pub mod pixels;
pub mod rose;
pub mod slants;
pub mod stained;
mod tiling;

#[cfg(test)]
mod tests;
#[cfg(test)]
mod tests_stained;
