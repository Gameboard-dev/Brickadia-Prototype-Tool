//! From a description of a form to its bricks.
//!
//! A [`Spec`] is everything the editor lets a player change. [`build`] turns
//! it into a curve, the curve into a solid, and the solid into bricks, picking
//! the planar fitter whenever the form is a flat outline pushed straight
//! through the grid (it can stretch ramps; the volume fitter cannot yet).

use crate::curves::{arch, catmull_rom, circle3, rational_bezier, ArchType, Circle, Control};
use crate::fit_lathe::{fit_lathe, Lathe};
use crate::fit_planar::{self, fit_planar, fit_planar_towards};
use crate::fit_pyramid::{fit_pyramid, Pyramid};
use crate::fit_round::{fit_round_on, Round};
use crate::fit_volume::{self, fit_volume};
use crate::par::Threads;
use crate::sdf::{Field, Fill, Region, Stroke};
use crate::shapes::{CellBrick, Special, CUBE, UPRIGHT};
use glam::{DVec2, DVec3};
use std::f64::consts::PI;

// In a file of its own, as one form that shares nothing with the others
// but the flat outline it ends as.
mod cube;
pub use cube::sides as cube_sides;

// An arch's legs to the ground, in a file of their own: what they are, when
// an arch may have them, and their parts beside its outline.
mod legs;
pub use legs::{no_columns, refused as legs_refused, takes_columns, tube_parts, Legs, LEAST_COLUMN, MOST_PLINTH};

/// Make a pillar's order, or an arch's column, the order it is built as
/// where the form is too thin for the one asked, and say why (see
/// `pillar::settle` and `legs::settle`), or a stained
/// form's picture where none can be drawn, or a spline's glass where it
/// cannot be glazed (`glass::settle`), or a Canvas where its form has no
/// flat face (`canvas::settle`), or bricks on a curved form
/// (`pattern::settle`); `None` where nothing changed.
/// What the editor and MCP call before a form is built, so that a setting
/// never shows an order its bricks are not.
pub fn settle_orders(spec: &mut Spec) -> Option<String> {
    match spec.form {
        Form::Pillar => crate::pillar::settle(&mut spec.pillar, 2.0 * spec.radius),
        Form::Arch(_) => legs::settle(spec),
        // (a plant's Ivy, where it would grow none: see `tree::settle`)
        Form::Tree => crate::tree::settle(spec),
        _ => None,
    }
    // (glass, on any form that takes it: a picture where none can be drawn, a spline that cannot be glazed; see `glass::settle`)
    .or_else(|| crate::glass::settle(spec))
    // (a Canvas on a ring, a band, a round tube or a hedge: see `canvas::settle`)
    .or_else(|| crate::canvas::settle(spec))
    // (bricks on a curved form: see `pattern::settle`)
    .or_else(|| crate::pattern::settle(spec))
}

// Why a form could not be built, as an enum that automatic brick size can
// tell apart without reading words.
mod error;
pub use error::{grouped, BuildError};

// The rest by concern, a file each: what each form is, the solid a form
// is, the fitter it goes to, patterns on its faces, a plant's and a
// lawn's models. `build` and its passes stay here.
mod form;
pub use form::*;
mod faces;
use faces::*;
mod solid;
pub use solid::*;
mod fitters;
use fitters::*;
mod grown;
pub use grown::*;
mod walled;
pub use walled::walled;
mod water_points;
pub use water_points::*;

/// A form to build. Lengths are in cells; points sit in cell space, where
/// whole numbers are cell corners and halves are cell centres.
#[derive(Clone, PartialEq, Debug)]
pub struct Spec {
    pub form: Form,
    pub points: Vec<DVec3>,
    /// Bezier: how hard each point pulls the curve (1 where missing). The
    /// editor also keeps a mark of its own here on a form it made at
    /// random (its `state::MADE`), which no fitter reads on another form.
    pub weights: Vec<f64>,
    pub radius: f64,
    /// Per-axis scale of `radius`: a sphere's into an ellipsoid, a circle's
    /// within its plane into an ellipse (and across it, a round tube's
    /// depth), a pyramid's base, and a cube's or a piece of furniture's
    /// box. A hedge or reeds with one point: how long, in thicknesses.
    pub stretch: DVec3,
    /// How tall: an arch's crown above its feet, a pyramid's apex, a maze's
    /// walls, a plant. `None` takes what is natural to the form.
    pub rise: Option<f64>,
    /// Width of a curve's band, or of a hollow form's wall
    pub thick: f64,
    /// how far a flat curve is pushed through the grid
    pub depth: i32,
    /// A curve: fill the area it encloses. A 3D form: solid, not a shell.
    pub fill: bool,
    pub closed: bool,
    /// a curve as a round tube instead of a flat band
    pub tube: bool,
    /// A round tube lying flat, a circle's among them: built as flat bands of
    /// different widths laid side by side, each standing proud of the next,
    /// instead of as a pipe with its edges chamfered round.
    pub protrude: bool,
    /// Circle: the axis (0, 1, 2) the ring faces
    pub plane: usize,
    /// Sphere: keep only heights `lo..hi` relative to its centre. A dome is
    /// `(0, ∞)`; a segment has both ends finite.
    pub cut: Option<(f64, f64)>,
    /// Mirror the finished form along x, y or z, about the middle of its
    /// points: a dome becomes a bowl, an arc bends the other way.
    pub flip: [bool; 3],
    /// Where the form is its own mirror image, make its bricks so too (see
    /// [`symmetrise`]).
    pub symmetric: bool,
    /// Make the form itself symmetric along x, y or z: its low side along
    /// that axis is kept and the high side replaced by its mirror image,
    /// about the middle of the form's points (see [`mirrored`]). Unlike
    /// `symmetric`, which only tidies the bricks of a form that is already
    /// its own mirror image, this changes the form: an arch with one foot
    /// higher than the other becomes an arch with both feet as the low
    /// side's is, and a point added to one side of a circle appears on the
    /// other too.
    pub mirror: [bool; 3],
    /// The longest a brick may be along any axis, in this spec's cells: the
    /// game's longest brick, [`crate::bricks::MOST`] microbricks, and so
    /// fewer cells in a spec shrunk to a larger brick size (see `coarse`).
    /// Not a setting: the Longest brick setting it was (80 by default) was
    /// removed (the user, 2026-11-21), since a longer brick changes no shape
    /// and the game takes any length up to that.
    pub max_ext: i32,
    /// How far one sloped piece of an outline, a pyramid's slope or a mesh's
    /// stretched ramp may reach, in this spec's cells: [`REACH`]
    /// microbricks, fewer in a spec shrunk to a larger brick size. Not a
    /// setting either; see [`REACH`] for why it is not the longest brick.
    pub reach: i32,
    /// How the finished form is turned, in quarter turns: one of the game's
    /// 24 orientations (`shapes::ORIENT`), [`UPRIGHT`] for not at all. The
    /// form is fitted as it stands and its bricks are turned afterwards,
    /// about the middle of its points (see [`Turn`]), so a form is the same
    /// bricks whichever way it faces, and forms that can only be fitted
    /// upright (a pyramid, a profile spun about the vertical) can lie on
    /// their sides.
    pub turned: u8,
    /// The angle the form's own brick grid stands at, as a quaternion
    /// (x, y, z, w); `[0, 0, 0, 1]` for none. The game keeps bricks on
    /// grids, and a grid other than the world's can stand at any angle. A
    /// form turned by anything but quarter turns is on such a grid of its
    /// own: fitted here exactly as if it were not turned at all, which is
    /// why nothing in this library reads this, and turned as a whole by
    /// whatever places it (the editor's view, the file it copies).
    pub grid: [f64; 4],
    /// Where that grid is: what is added to a point of the form, once
    /// turned by `grid`, to find it in the world. In cells. All zero for a
    /// grid that is not turned.
    pub grid_at: [f64; 3],
    /// Which grid the form is on. Forms with the same number share a grid:
    /// they are turned and moved together, and kept clear of each other.
    pub on_grid: u32,
    /// Which group the form is in; 0 for none. The forms of a group are
    /// the parts of one prefab pasted from several grids (a part a grid):
    /// moved, each with its grid, by the same distance, so that they stand
    /// as they stood with each other (see the editor's `state::group`).
    /// Nothing in this library reads it.
    pub group: u32,
    /// The touches of a brush on a lawn's ground (the `Landscape` form):
    /// where each touched, and its range, what it does
    /// and its amount (see `grass_touches`). `pull_reach` is the range of
    /// a touch saved without one.
    ///
    /// They were once points added to any form to pull it out of shape,
    /// hence the names. That was removed from every form but the lawn,
    /// because it gave bad results on the sphere and the rest: a save that
    /// gives another form any is refused (`ReadError::PullsOffGrass`), and
    /// nothing builds them.
    pub pulls: Vec<(DVec3, DVec3)>,
    pub pull_reach: f64,
    /// A flat band or filled outline laid as stepping stones with gaps
    /// between them, in place of solid brick (see [`crate::pattern`]).
    /// `None` for solid. Forms that are not flat take no notice of it.
    pub stones: Option<crate::pattern::Stones>,
    /// A flat band or filled outline laid as a mosaic of coloured tiles
    /// (see [`crate::pattern`]). `None` for none. If `stones` is set too,
    /// the stones are laid.
    pub mosaic: Option<crate::pattern::Mosaic>,
    /// A sphere, an arch or a box glazed: panes of the game's glass in a
    /// frame (see [`crate::glass`]). `None` for none. Other forms take no
    /// notice of it, and it takes the place of `mosaic` and `stones`.
    pub glass: Option<crate::glass::Glass>,
    /// A filled arch, a circle, a box or a filled spline laid as a Canvas:
    /// a picture on its flat faces, a cell a microbrick (see
    /// [`crate::canvas`]). `None` for none. Other forms take no notice of
    /// it, and it takes the place of `glass`, `mosaic` and `stones`.
    pub canvas: Option<crate::canvas::Canvas>,
    /// What a Canvas is drawn from: its prompt, the seed of the next
    /// picture, and the picture itself, kept with the form and saved with
    /// it (see [`crate::canvas::picture`]). Kept when the Canvas is taken
    /// off, so that choosing it again brings the picture back.
    pub picture: crate::canvas::picture::Picture,
    /// Each face's own picture, where the Canvas has one a face
    /// (`Canvas::per_face`, see [`crate::canvas::faces`]): kept, with the
    /// face's name, while the face is too small to carry it, so that it
    /// comes back with the face, and saved with the form.
    pub face_pictures: Vec<(crate::canvas::faces::Face, crate::canvas::picture::Picture)>,
    /// Whether the form is joined to the other forms on its grid, and how
    /// far the fillet where they meet reaches along each of them, in cells:
    /// `Some(0.0)` is a plain union with a sharp crease, `None` a form that
    /// stands clear of the others. It changes nothing about the form's own
    /// bricks, so no fitter reads it: only what puts several forms together
    /// does (see [`crate::blend`]). It is kept here and not beside the form's
    /// place because everything that remembers a form (undo, a save, the
    /// clipboard) remembers its spec, and a join that undo forgot was the
    /// fault this replaced.
    pub blend: Option<f64>,
    /// Whether a joined form is taken away from the forms it is joined to,
    /// and not added to them: a window through a wall, a hole through a
    /// sphere. It means something only with `blend` set, which is then how
    /// far the rim of the hole is rounded. None of the form's own bricks are
    /// built (see [`crate::blend`]). Kept here for the reason `blend` is.
    pub carve: bool,
    /// Whether the form is built as clipped hedge in place of plain brick:
    /// the Plant form's hedge, grown over the form's own solid (see
    /// [`crate::tree::over`]). An arch takes notice of it (see
    /// [`Spec::hedged`]); `tree` then says how the hedge is grown. A
    /// setting of its own and not the maze's (`maze.hedge`), which would
    /// have asked for an arch of hedge over MCP as the ninth value of
    /// `maze`.
    pub hedge: bool,
    /// Which tree a `Form::Tree` is (see [`crate::tree`]). Other forms take no notice of it.
    pub tree: crate::tree::Tree,
    /// Which lawn a `Form::Landscape` is (see [`crate::grass`]). Other forms take no notice of it.
    pub grass: crate::grass::Grass,
    /// Which furniture a `Form::Furniture` is (see [`crate::furniture`]). Other forms take no notice of it.
    pub furniture: crate::furniture::Furniture,
    /// Which maze a `Form::Maze` is (see [`crate::maze`]). Other forms take no notice of it.
    pub maze: crate::maze::Maze,
    /// Which mesh a `Form::Imported` is, and how it is fitted (see [`crate::mesh`]). Other forms take no notice of it.
    pub import: crate::mesh::Import,
    /// Which pillar a `Form::Pillar` is (see [`crate::pillar`]). Other forms take no notice of it.
    pub pillar: crate::pillar::Pillar,
    /// How a `Form::Sphere` is drawn out past round, and a round
    /// greenhouse's roof on a glazed `Form::Circle` (see
    /// [`crate::rotunda`]). Other forms take no notice of it.
    pub rotunda: crate::rotunda::Rotunda,
    /// An arch's legs to the ground (see [`Legs`]), `None` for none. Other
    /// forms take no notice of them, and an arch that may not stand on them
    /// (see [`legs_refused`]) is built without.
    pub legs: Option<Legs>,
    /// The bricks of a `Form::Bricks` (see [`crate::bricks`]). Other forms
    /// take no notice of them. Shared and not copied: everything that
    /// remembers a form (undo every frame, the view's notes of what it
    /// drew) clones its spec, and a pasted prefab may be a hundred
    /// thousand bricks. Two specs that share the list compare equal at
    /// once (`Arc`'s `PartialEq` checks the pointer first for `Eq` types).
    pub bricks: std::sync::Arc<Vec<crate::bricks::Brick>>,
    /// The most cells the form may span at the brick size it is built at;
    /// more is refused as [`BuildError::TooLarge`]. [`USUAL_MOST_CELLS`]
    /// unless whoever builds it says otherwise: the editor's setting "Most
    /// cells in one form", kept on the computer and never in a save.
    ///
    /// Carried on the form and not kept in a `static`, so that two builds
    /// at once, or two tests, may each have their own, and so that a
    /// build's answer depends on nothing but what it was given. It is no
    /// part of the save text (`report::spec_text` writes a list of its
    /// own), so a form read from a save has the usual limit until the
    /// editor gives it the computer's (the editor's `state::fitted`).
    pub most_cells: i64,
}

impl Default for Spec {
    fn default() -> Self {
        Spec {
            form: Form::Arch(ArchType::Round),
            points: Vec::new(),
            weights: Vec::new(),
            radius: 8.0,
            stretch: DVec3::ONE,
            rise: None,
            thick: 2.0,
            depth: 2,
            fill: false,
            closed: false,
            tube: false,
            protrude: false,
            plane: 2,
            cut: None,
            flip: [false; 3],
            symmetric: false,
            mirror: [false; 3],
            turned: UPRIGHT,
            grid: [0.0, 0.0, 0.0, 1.0],
            grid_at: [0.0; 3],
            on_grid: 0,
            group: 0,
            pulls: Vec::new(),
            pull_reach: 8.0,
            stones: None,
            mosaic: None,
            glass: None,
            canvas: None,
            picture: Default::default(),
            face_pictures: Vec::new(),
            blend: None,
            carve: false,
            hedge: false,
            tree: crate::tree::Tree::of(crate::tree::Kind::Pine),
            grass: crate::grass::Grass::default(),
            furniture: crate::furniture::Furniture::of(crate::furniture::Kind::Bookcase),
            maze: crate::maze::Maze::default(),
            import: crate::mesh::Import { colours: crate::mesh::form::USUAL_COLOURS, ..crate::mesh::Import::default() },
            pillar: crate::pillar::Pillar::default(),
            rotunda: crate::rotunda::Rotunda::default(),
            legs: None,
            bricks: Default::default(),
            max_ext: crate::bricks::MOST,
            reach: REACH,
            most_cells: USUAL_MOST_CELLS,
        }
    }
}

// Every form is fitted as closely as its bricks can follow it, whatever
// that costs in bricks: no fitter trades closeness for a lower count. There
// was a price on each brick (the Simplify slider, then a fixed quarter of a
// cell once the Detail section went), and it is gone by the user's rule
// (2026-11-21): "Do not sacrifice geometric fidelity for sake of lower brick
// count. It's unnecessary. Brickadia and our own renderer already implement
// optimizations to make it so." See docs/algorithm.md, "Closest fit".

/// Bricks and how well they fit.
#[derive(Clone, Debug, Default)]
pub struct Built {
    pub bricks: Vec<CellBrick>,
    /// volume of the true form, in cells cubed
    pub solid: f64,
    /// volume where bricks and form disagree
    pub error: f64,
    /// the form's curve, for drawing; empty for forms without one
    pub path: Vec<DVec3>,
    /// the brick size it was fitted at, in cells
    pub grain: i32,
    /// `solid` and `error` are still to be measured (see `build_at`)
    pub unmeasured: bool,
    /// For a form laid as a pattern of colours (a mosaic): which of the
    /// pattern's colours each brick is, in the order of `bricks`. Empty for
    /// every other form, whose colouring is the editor's own affair.
    pub shades: Vec<u8>,
    /// Where ramps that run on were joined into one (`fit_volume::join`):
    /// a brick's index, and a place along its slope's first axis across,
    /// in order of index. Its ramp is the same solid cut there
    /// (`fit_volume::split_ramp`), and a blend or stripes that change
    /// colour along the slope cut it there, so that it is coloured as the
    /// ramps it was joined from were (`editor/src/paint.rs`).
    pub seams: Vec<(u32, i32)>,
    /// For a glazed form, what each brick's colour follows, where a change
    /// of colour alone (Colours, Transparency) leaves every brick where it is (see
    /// [`crate::glass::hue`]): to recolour it by, [`Built::recoloured`].
    /// `None` for every other build, which is built again for any change.
    pub tints: Option<std::sync::Arc<crate::glass::hue::Tints>>,
    /// For a window drawn from a picture (`glass::TINTED`): each brick's own
    /// colour, sRGB, in the order of `bricks`, `None` for a brick coloured by
    /// its shade alone (the frame). Empty for every other form. A picture's
    /// colours are as many as it has, more than a shade's byte can number.
    pub colours: Vec<Option<[u8; 3]>>,
    /// The parts of the build on grids of their own, turned to follow a
    /// curved wall of bricks or cobbles (see [`crate::curved`]): a maze's
    /// round walls, a band laid as a wall. Their bricks are in their own
    /// grids' cells and are no part of `bricks`, which are those on the
    /// form's grid. Empty for most builds.
    pub turned: Vec<crate::curved::Turned>,
}

impl Built {
    /// These bricks, built from `from`, coloured as `to` colours them:
    /// where `to` is `from` changed in nothing but the colours of its glass
    /// ([`crate::glass::Glass::uncoloured`]) and the build kept what its
    /// colours follow ([`Built::tints`]), the same bricks in the same
    /// places and order with their colour numbers made anew, in a
    /// millisecond or so where fitting them again took up to seconds.
    /// `None` where `to` must be built.
    pub fn recoloured(&self, from: &Spec, to: &Spec) -> Option<Built> {
        let tints = self.tints.as_ref()?;
        let glass = to.glass?.clamped();
        let uncoloured = |s: &Spec| Spec { glass: s.glass.map(crate::glass::Glass::uncoloured), ..s.clone() };
        (uncoloured(from) == uncoloured(to)).then(|| Built { shades: tints.shades(&glass, &self.shades), ..self.clone() })
    }

    /// The places along its slope where brick `i` was joined from ramps
    /// that run on (see [`Built::seams`]); none for most bricks.
    pub fn seams_of(&self, i: usize) -> Vec<i32> {
        let from = self.seams.partition_point(|s| (s.0 as usize) < i);
        self.seams[from..].iter().take_while(|s| s.0 as usize == i).map(|s| s.1).collect()
    }
}

/// How far one sloped piece may reach, in microbricks: along an outline
/// (`fit_planar`, and the turned profiles, columns, mazes and patterns laid
/// with it), along a pyramid's slope from one level to the next
/// (`fit_pyramid`), and along a mesh's stretched ramps (`mesh::guided`).
///
/// It was the Longest brick setting, 80 by default, until the user removed
/// that setting (2026-11-21) and every brick became free to be as long as
/// the game allows ([`crate::bricks::MOST`]). Everywhere else the longest
/// brick only says how far alike cells are joined into one brick, which
/// changes no shape. Here it says which slopes may be tried: a longer reach
/// lets a gentler slope be laid as one piece where at 80 it was a run of
/// steps, and so moves the surface towards the form. The user asked for
/// that closer fit (2026-11-21), so the reach is the game's longest brick
/// too. It is kept apart from [`Spec::max_ext`] all the same, so that
/// `core/tests/reach.rs` can build a form at the old reach and show the new
/// one fits it at least as closely.
pub const REACH: i32 = crate::bricks::MOST;

/// The furthest apart, in cells, a form's points may be, and the largest its
/// radius or rise may be. Checked before anything is computed: a point
/// dragged off towards the horizon once asked for a curve millions of cells
/// long, and the search structures for it exhausted memory before the size
/// check that would have refused it.
///
/// It was 1000, and an oak at the top of a slider that reached it was too
/// short for the user (2026-11-18). It is 25,000, the ceiling the user
/// offered for the editor's "Sliders go up to": a fixed bound keeps every
/// length well inside an `i32` of game units (two to a cell, so 50,000)
/// and every table sized by a length finite, where no bound at all would
/// leave each such table to its own guard. It is not what keeps a large
/// form from using too much memory or time: that is the count of cells
/// ([`Spec::most_cells`], checked per form at the brick size it is built
/// at), so a form inside this span may still be refused as too many cells,
/// with a message that says so. A plant 2000 tall builds, in coarser
/// bricks (see `Sizing::FinestAllowed`).
pub const MAX_SPAN: f64 = 25_000.0;

/// The most cells a build may span unless it is told otherwise
/// ([`Spec::most_cells`]). The volume fitter keeps a byte per cell, so
/// this bounds its memory at 32 MB, which a browser tab allows comfortably;
/// a whole build of that many cells, measured, held about 90 MB at its
/// height (an oak 400 tall, 2026-11-19).
///
/// The editor lets the user raise it ("Most cells in one form", the user,
/// 2026-11-19: "so the user can just enter anything and accept the
/// consequences"). Memory is then about 3 bytes a cell at the most, so a
/// limit of a billion may ask for some 3 GB. Past this limit that memory
/// is asked of the system before the build begins (`check_size`), so a
/// computer that has not that much says so ([`BuildError::OutOfMemory`])
/// and the program is not stopped part of the way through.
pub const USUAL_MOST_CELLS: i64 = 32_000_000;

/// The most points a form may have. Checked where a form is read
/// (`report::parse_spec`), so that a save opened from a file or the
/// clipboard is held to what a tool call over MCP is: a save may be
/// anyone's, and a million points within [`MAX_SPAN`] would each be
/// carried through the curve and its fitter. The editor's MCP route
/// checks the same number (`mcp::MAX_POINTS`).
pub const MOST_POINTS: usize = 64;

/// The most touches of a brush a patch of grass's ground may have, which
/// are its added points (see `tree_lay`); no other form has any. A stroke
/// of the brush is tens of touches, and each costs a little arithmetic for
/// each tuft. The editor's dragging is held to it too.
///
/// 480: Randomize keeps each pond as its touch and the 16 points of its
/// shore ([`POND_POINT`], which are not touches of the brush and cost the
/// build nothing per tuft), each river as its control points, and the
/// valleys as touches; on a landscape 500 by 400 that was 185 of the 240
/// there were, and too few were left for the brush (land107). See
/// `grass::tests::large::randomize_keeps_within_the_touches_a_lawn_takes`.
pub const MOST_TOUCHES: usize = 480;

impl Spec {
    /// Whether this is a lawn, the one form whose added points (`pulls`)
    /// are read: they are the touches of the brush on its ground.
    pub fn is_grass(&self) -> bool {
        self.form == Form::Landscape
    }
}

/// Round a length in cells to whole game units (half cells).
pub fn snap(v: f64) -> f64 {
    (v * 2.0).round() / 2.0
}

impl Spec {
    /// The same form with every point and length on the game's unit grid.
    ///
    /// Brick positions are whole units, so a form placed between units can
    /// only be approximated by bricks that are all slightly off it: the fit
    /// along a curve then drifts in and out instead of following it. On the
    /// grid, a form's own symmetries and straight edges line up with the
    /// bricks' and come out exact.
    pub fn snapped(&self) -> Spec {
        let mut s = self.clone();
        for p in &mut s.points {
            *p = DVec3::new(snap(p.x), snap(p.y), snap(p.z));
        }
        s.radius = snap(s.radius).max(0.5);
        s.thick = snap(s.thick).max(0.5);
        s.rise = s.rise.map(|r| snap(r).max(0.5));
        s.cut = s.cut.map(|(lo, hi)| (snap(lo), snap(hi)));
        // (a lawn's touches: where each touched is kept as it is, its range and amount on the grid)
        for pull in &mut s.pulls {
            pull.1 = DVec3::new(snap(pull.1.x), snap(pull.1.y), snap(pull.1.z));
        }
        s.pull_reach = snap(s.pull_reach).max(1.0);
        s
    }
}

/// Build a form. The spec is snapped to the unit grid first (see
/// [`Spec::snapped`]), so nothing off the grid can reach the fitters.
pub fn build(spec: &Spec) -> Result<Built, String> {
    build_as(spec, true)
}

/// A turn of a form's bricks by quarter turns about a point of the lattice.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Turn {
    orientation: u8,
    about: [i32; 3],
}

impl Turn {
    /// The turn `spec` asks for: about the middle of its points, to the
    /// nearest lattice point, so that turned bricks are on the lattice too.
    pub fn of(spec: &Spec) -> Turn {
        let about = [0, 1, 2].map(|k| {
            let lo = spec.points.iter().map(|p| p[k]).fold(f64::INFINITY, f64::min);
            let hi = spec.points.iter().map(|p| p[k]).fold(f64::NEG_INFINITY, f64::max);
            if lo.is_finite() { ((lo + hi) / 2.0).round() as i32 } else { 0 }
        });
        Turn { orientation: spec.turned % 24, about }
    }

    pub fn is_none(&self) -> bool {
        self.orientation == UPRIGHT
    }

    fn parts(&self) -> ([usize; 3], [f64; 3], [f64; 3]) {
        let o = crate::shapes::ORIENT[self.orientation as usize];
        (o.perm.map(|p| p as usize), [0, 1, 2].map(|i| if o.neg >> i & 1 == 1 { -1.0 } else { 1.0 }), self.about.map(|v| v as f64))
    }

    /// Where a point of the form as fitted is once the form is turned.
    pub fn point(&self, p: DVec3) -> DVec3 {
        let (perm, sign, about) = self.parts();
        DVec3::from_array([0, 1, 2].map(|i| about[i] + sign[i] * (p[perm[i]] - about[perm[i]])))
    }

    /// The reverse: where a point of the turned form was as fitted.
    pub fn back(&self, p: DVec3) -> DVec3 {
        let (perm, sign, about) = self.parts();
        let mut q = DVec3::ZERO;
        for i in 0..3 {
            q[perm[i]] = about[perm[i]] + sign[i] * (p[i] - about[i]);
        }
        q
    }

    /// [`Turn::back`] for a direction.
    pub fn back_way(&self, d: DVec3) -> DVec3 {
        let (perm, sign, _) = self.parts();
        let mut q = DVec3::ZERO;
        for i in 0..3 {
            q[perm[i]] = sign[i] * d[i];
        }
        q
    }

    /// A point of the lattice turned, as a corner of [`Turn::brick`]'s box.
    fn lattice_point(&self, p: [i32; 3]) -> [i32; 3] {
        let o = crate::shapes::ORIENT[self.orientation as usize];
        std::array::from_fn(|i| {
            let j = o.perm[i] as usize;
            if o.neg >> i & 1 == 1 { self.about[i] - (p[j] - self.about[j]) } else { self.about[i] + (p[j] - self.about[j]) }
        })
    }

    fn brick(&self, b: &CellBrick) -> CellBrick {
        let o = crate::shapes::ORIENT[self.orientation as usize];
        let (mut min, mut ext) = ([0; 3], [0; 3]);
        for i in 0..3 {
            let j = o.perm[i] as usize;
            ext[i] = b.ext[j];
            min[i] = if o.neg >> i & 1 == 1 { self.about[i] - (b.min[j] + b.ext[j] - self.about[j]) } else { self.about[i] + (b.min[j] - self.about[j]) };
        }
        CellBrick { special: b.special.turned(self.orientation), mask: crate::shapes::transform_mask(b.mask, self.orientation as usize), min, ext }
    }
}

/// Where `spec`'s build puts a brick its form laid upright and unflipped,
/// at grain 1 (a furniture model's brick): mirrored and turned as the spec
/// stands, as `build_at` and `try_build` do. The join that follows makes
/// each brick a union of whole such bricks, in another order; so a brick
/// named by its place in the model's list (a lamp, `furniture::Model::lamps`)
/// is found among the joined bricks as the one whose box holds this one's
/// (`editor/src/brz.rs`), never by its index.
pub fn placed(spec: &Spec, b: &CellBrick) -> CellBrick {
    let mut b = *b;
    for (k, twice) in mirrors(spec).iter().enumerate() {
        let Some(twice) = twice else { continue };
        b.min[k] = *twice as i32 - b.min[k] - b.ext[k];
        b.mask = crate::shapes::mirror_mask(b.mask, k);
        b.special = b.special.mirrored(k);
    }
    let turn = Turn::of(&spec.snapped());
    if turn.is_none() { b } else { turn.brick(&b) }
}

/// [`build`], with the choice of leaving the fit unmeasured.
pub fn build_as(spec: &Spec, measured: bool) -> Result<Built, String> {
    build_with(spec, measured, Threads::available())
}

/// [`build_as`], on so many threads.
///
/// A build is the same bricks in the same order whatever `threads` is (see
/// [`crate::par`], and the test `a_build_is_the_same_on_any_number_of_threads`):
/// the number decides only how long it takes. It is given here, where a
/// build starts, and handed down to each part that shares work out, so
/// that the cores are counted once a build and a test can ask for one
/// thread or several.
pub fn build_with(spec: &Spec, measured: bool, threads: Threads) -> Result<Built, String> {
    try_build(spec, measured, threads).map_err(String::from)
}

/// [`build_with`], with why it failed as a [`BuildError`] and not as words:
/// for a caller that does something different by why.
pub fn try_build(spec: &Spec, measured: bool, threads: Threads) -> Result<Built, BuildError> {
    // Placed bricks are what they are: nothing to fit, turn or measure.
    if spec.form == Form::Bricks {
        let bricks = crate::bricks::cells(&spec.bricks);
        let solid = bricks.iter().map(CellBrick::volume).sum();
        return Ok(Built { bricks, solid, grain: 1, ..Built::default() });
    }
    // (a Canvas is laid by glass's layout of a flat face, as the Canvas's own glass: see `canvas::glazed`)
    let glazed = crate::canvas::glazed(spec);
    let spec = glazed.as_ref().unwrap_or(spec);
    let mut built = build_upright(spec, measured, threads)?;
    let turn = Turn::of(&spec.snapped());
    if !turn.is_none() {
        // (each seam turned as the point of its ramp's slope there, and read
        // as a place along the turned ramp's first axis across, which may be
        // the turn of the other: `fit_volume::slope_point`)
        for seam in &mut built.seams {
            let b = &built.bricks[seam.0 as usize];
            let (Some(p), Some((axis, ..))) = (crate::fit_volume::slope_point(b, seam.1), crate::fit_volume::ramp_slope(&turn.brick(b))) else { continue };
            seam.1 = turn.lattice_point(p)[[1, 0, 0][axis]];
        }
        built.seams.sort_unstable();
        built.bricks = built.bricks.iter().map(|b| turn.brick(b)).collect();
        built.path = built.path.iter().map(|p| turn.point(*p)).collect();
        // (a part on a grid of its own turns with its grid, its bricks as they are in it)
        built.turned = built.turned.iter().map(|part| part.turned(|p| turn.point(p))).collect();
    }
    Ok(built)
}

/// [`build_as`], before the form is turned.
///
/// Forms laid out whole (spheres, pipes, pyramids) are measured against the
/// form after they are built, and for those the measuring takes several
/// times as long as the building: four fifths of a large sphere's time.
/// While a form is being dragged only its bricks are wanted, many times a
/// second, so the editor builds unmeasured then and measures once when the
/// mouse is let go. An unmeasured build has `unmeasured` set and its `solid`
/// and `error` at 0.
fn build_upright(spec: &Spec, measured: bool, threads: Threads) -> Result<Built, BuildError> {
    // (a landscape has no radius: it is the area inside its dots, and 0 is its reach past them, see `landscape_area`)
    if !(spec.thick > 0.0) || spec.depth < 1 || !(spec.radius > 0.0 || spec.form == Form::Landscape && spec.radius == 0.0) || spec.max_ext < 1 {
        return Err(BuildError::NotPositive);
    }
    if spec.points.iter().any(|p| !p.is_finite()) {
        return Err(BuildError::NotANumber);
    }
    let lo = spec.points.iter().fold(DVec3::MAX, |a, p| a.min(*p));
    let hi = spec.points.iter().fold(DVec3::MIN, |a, p| a.max(*p));
    let too_far = !spec.points.is_empty() && (hi - lo).max_element() > MAX_SPAN;
    let too_big = spec.radius * spec.stretch.max_element() > MAX_SPAN
        || spec.rise.is_some_and(|r| r > MAX_SPAN)
        || spec.thick > MAX_SPAN
        || spec.depth as f64 > MAX_SPAN;
    if too_far || too_big {
        return Err(BuildError::TooFar { most: MAX_SPAN });
    }
    // (each form's rule is its `Sizing`, whose variants say why each form has the one it has)
    let sizing = spec.form.facts().sizing;
    if sizing == Sizing::Always1 {
        return build_at(spec, 1, measured, threads);
    }
    // (glazed, at single microbricks whatever size is asked for: its bars are one or two microbricks wide, and coarser there is no bar; see `glass`)
    if crate::glass::glazed(spec) {
        // (and a round window at least deep enough for its pane to be set into its frame on both faces: see `glass::LEAST_WINDOW`; a box glazed as one window is held to it in `glass::cube`)
        let depth = crate::glass::depth(spec);
        if depth != spec.depth {
            return build_at(&Spec { depth, ..spec.clone() }, 1, measured, threads);
        }
        return build_at(spec, 1, measured, threads);
    }
    // (a form built as hedge, by a maze's rule and for its reason: a tuft is the same few cells at any size of arch)
    match if spec.hedged() { Sizing::Finest } else { sizing } {
        Sizing::Finest => {
            let fine = build_at(spec, 1, measured, threads);
            if matches!(fine, Err(BuildError::TooMuchHedge { .. })) {
                for &grain in &GRAINS[1..] {
                    match build_at(spec, grain, measured, threads) {
                        Err(BuildError::TooMuchHedge { .. }) => {}
                        // (anything else it cannot be at that size, and the first refusal is the one to tell)
                        Err(_) => break,
                        built => return built,
                    }
                }
            }
            fine
        }
        Sizing::FinestAllowed => finest_that_fits(spec, GRAINS[GRAINS.len() - 1], measured, threads),
        Sizing::FinestThatFits => match finest_that_fits(spec, spec.snapped().coarsest_grain(), measured, threads)? {
            // (too small to hold even one brick)
            built if built.bricks.is_empty() && built.turned.iter().all(|part| part.bricks.is_empty()) => Err("the form is too small to build".into()),
            built => Ok(built),
        },
        Sizing::Always1 => build_at(spec, 1, measured, threads),
    }
}

/// `spec` at single microbricks, or where that is refused as more cells
/// than [`Spec::most_cells`] (or more memory than the computer gives,
/// where the limit has been raised past it), at the finest brick size up to
/// `coarsest` that is not; if every size is refused, the coarsest's refusal.
///
/// The finest first, because it is the closest fit and nearly always the
/// size kept: a size refused as too large is refused before its fitting
/// begins (`check_size`), so each one passed over costs next to nothing.
/// (It was a brick budget, the user's Brick budget and Brick size, which
/// held a large form to some 2,500 bricks in coarser ones; the user
/// dropped them, 2026-11-21: "the 'Detail' section is redundant", their
/// counts losing relevance "at very large brick counts, which is an
/// implied use of the tool".)
fn finest_that_fits(spec: &Spec, coarsest: i32, measured: bool, threads: Threads) -> Result<Built, BuildError> {
    let sizes: Vec<i32> = GRAINS.iter().copied().filter(|g| *g == 1 || *g <= coarsest).collect();
    let (last, finer) = sizes.split_last().expect("GRAINS holds 1");
    for &grain in finer {
        match build_at(spec, grain, measured, threads) {
            Err(BuildError::TooLarge { .. } | BuildError::OutOfMemory { .. }) => {}
            other => return other,
        }
    }
    build_at(spec, *last, measured, threads)
}

/// `spec` built at brick size `grain` and no other, as [`build_as`] builds
/// it at each size it tries: for tests of what a size refuses.
#[cfg(test)]
pub(crate) fn build_in(spec: &Spec, grain: i32) -> Result<Built, BuildError> {
    build_at(spec, grain, true, Threads::available())
}

/// The brick sizes a form may be built at: single microbricks, and the
/// larger sizes a form too large for that steps up to.
pub const GRAINS: [i32; 6] = [1, 2, 3, 4, 6, 8];

/// How many bricks across its thickness a ring (a circle built as a round
/// tube, not filled) must be at the least, when automatic mode chooses its
/// brick size: the brick size is at most its thickness over this.
///
/// Four, as a round solid needs (see `Spec::coarsest_grain`), where any
/// other curve's band or tube needs two. A ring was a form of its own, the
/// torus, until it was found to be a circle built as a tube; the torus was
/// held to four and the circle to two, so the same ring was built in bricks
/// twice as large under its new name. The user compared a ring of radius 120
/// and 16 thick: at brick size 4 it is 929 bricks and 12.6% wrong, at 8 it
/// is 52 bricks and 33.3% wrong, and the coarser one no longer reads as
/// round. So the torus's rule was kept; 2.0 here would be the circle's old one.
pub const RING_BRICKS_ACROSS: f64 = 4.0;

impl Spec {
    /// Whether the form is built as hedge: it is asked to be, and is a form
    /// that can be. An arch can. Hedge is grown over any solid that has a
    /// distance function (see [`crate::tree::over`]), and [`curve`] would
    /// grow it over a spline or a Bézier curve as it does over an arch, so
    /// offering it there is this line and the panel's list; they are left
    /// out until they have been looked at as an arch has.
    pub fn hedged(&self) -> bool {
        self.hedge && matches!(self.form, Form::Arch(_))
    }

    /// The largest brick size a form too large for single microbricks may
    /// step up to (see [`Sizing::FinestThatFits`]).
    ///
    /// A wall has to be at least two bricks thick: measured on a shell 2
    /// thick, bricks 2 across left a third of its volume wrong, because the
    /// wall then straddles the bricks and half-fills each. A round solid
    /// needs four across (a ring too: see [`RING_BRICKS_ACROSS`]). And a
    /// flat form's depth must be a whole number of bricks, or coarsening
    /// would change how deep it is. Past these limits the form would no
    /// longer be built, so one too large at the coarsest size allowed is
    /// refused as too large.
    fn coarsest_grain(&self) -> i32 {
        let limit = match self.form {
            Form::Sphere if self.fill => self.radius * self.stretch.min_element() / 4.0,
            // a pyramid is exact at any size: nothing is gained by coarser bricks
            Form::Pyramid => 1.0,
            Form::Circle if self.tube && !self.fill => self.thick / RING_BRICKS_ACROSS,
            Form::Revolve if self.fill => f64::INFINITY,
            Form::Sphere | Form::Revolve => self.thick / 2.0,
            // (a mesh has no thinnest part that is known of: filled, any size may be tried)
            Form::Imported if self.fill => f64::INFINITY,
            Form::Imported => self.thick / 2.0,
            // a curve
            _ if self.fill => f64::INFINITY,
            _ => self.thick / 2.0,
        };
        let flat = self.form.facts().flat && !self.tube;
        GRAINS
            .iter()
            .rev()
            .copied()
            .find(|&g| g as f64 <= limit && (!flat || self.depth % g == 0))
            .unwrap_or(1)
    }
}

/// `spec` shrunk by `grain` and snapped: the form as the coarse lattice sees it.
fn coarse(spec: &Spec, grain: i32) -> Spec {
    let g = grain.max(1) as f64;
    let mut coarse = spec.clone();
    for p in &mut coarse.points {
        *p /= g;
    }
    coarse.radius /= g;
    coarse.thick /= g;
    coarse.rise = coarse.rise.map(|r| r / g);
    coarse.cut = coarse.cut.map(|(lo, hi)| (lo / g, hi / g));
    // (a touch's range and amount are lengths, and its middle number what it does: a flatten, a sharp edge, tufts or a terrain and its seed, see `FLATTENS`)
    coarse.pulls = spec.pulls.iter().map(|(at, by)| (*at / g, DVec3::new(by.x / g, by.y, by.z / g))).collect();
    coarse.pull_reach /= g;
    coarse.stones = spec.stones.map(|s| crate::pattern::Stones { size: s.size / g, gap: s.gap / g, ..s });
    coarse.legs = spec.legs.map(|l| Legs { ground: l.ground / g, plinth: (l.plinth as f64 / g).round() as i32, ..l });
    coarse.depth = ((spec.depth as f64 / g).round() as i32).max(1);
    coarse.max_ext = (spec.max_ext / grain.max(1)).max(1);
    coarse.reach = (spec.reach / grain.max(1)).max(1);
    // (a loose piece is as many microbricks across at any brick size: in larger bricks, fewer of them)
    coarse.import.loose = (spec.import.loose as f64 / g).ceil() as i32;
    coarse.snapped()
}

/// Make bricks the same on both sides of each plane the form itself is
/// symmetric about. Returns whether anything was changed.
///
/// The fitters are built to treat a form and its mirror image alike, and
/// tests hold them to it, but every case found so far where they did not was
/// found by eye, in a form a player had made. This is the guarantee for
/// those: along each axis, if the form is its own mirror image about the
/// middle of its bricks, the bricks on the low side are kept and the high
/// side is replaced with their mirror images.
///
/// An axis is left alone if the form is not symmetric along it (an arch is
/// not, top to bottom), or if a brick that lies across the middle is not its
/// own mirror image, since replacing one side would then leave that brick
/// overlapping or a hole beside it.
pub fn symmetrise(bricks: &mut Vec<CellBrick>, distance: &dyn Fn(DVec3) -> f64) -> bool {
    let mut changed = false;
    for k in 0..3 {
        if bricks.is_empty() {
            break;
        }
        let lo = bricks.iter().map(|b| b.min[k]).min().unwrap();
        let hi = bricks.iter().map(|b| b.min[k] + b.ext[k]).max().unwrap();
        // twice the mirror plane, to stay in whole numbers
        let twice = lo + hi;
        let mirror = |b: &CellBrick| {
            let mut m = *b;
            m.min[k] = twice - b.min[k] - b.ext[k];
            m.mask = crate::shapes::mirror_mask(b.mask, k);
            m.special = b.special.mirrored(k);
            m
        };
        // Is the form itself symmetric here? Asked at the middle of every
        // brick near its surface, and at the mirror image of each.
        let alike = bricks.iter().all(|b| {
            let mut p = DVec3::new(b.min[0] as f64 + b.ext[0] as f64 / 2.0, b.min[1] as f64 + b.ext[1] as f64 / 2.0, b.min[2] as f64 + b.ext[2] as f64 / 2.0);
            let here = distance(p);
            p[k] = twice as f64 - p[k];
            let there = distance(p);
            // far from the surface the distance is not exact, only its sign
            if here.abs() > 3.0 || there.abs() > 3.0 { (here < 0.0) == (there < 0.0) } else { (here - there).abs() < 1e-6 }
        });
        let across: Vec<&CellBrick> = bricks.iter().filter(|b| 2 * b.min[k] < twice && 2 * (b.min[k] + b.ext[k]) > twice).collect();
        if !alike || across.iter().any(|b| mirror(b) != **b) {
            continue;
        }
        let low: Vec<CellBrick> = bricks.iter().filter(|b| 2 * (b.min[k] + b.ext[k]) <= twice).copied().collect();
        let mut high: Vec<CellBrick> = bricks.iter().filter(|b| 2 * b.min[k] >= twice).copied().collect();
        let mut wanted: Vec<CellBrick> = low.iter().map(mirror).collect();
        let order = |b: &CellBrick| (b.min, b.ext, b.mask);
        high.sort_by_key(order);
        wanted.sort_by_key(order);
        if high != wanted {
            bricks.retain(|b| 2 * b.min[k] < twice);
            bricks.extend(wanted);
            changed = true;
        }
    }
    changed
}

/// Where a spec's form is mirrored: for each axis it is flipped along, twice
/// the coordinate of the mirror plane, which is the middle of its points.
///
/// Twice, and rounded to a whole number, so that the plane is on a lattice
/// plane or half way between two: a mirror anywhere else would move the
/// bricks off the lattice. Mirroring the finished bricks, instead of the
/// points before fitting, makes a flipped form the exact mirror image of the
/// unflipped one, brick for brick.
fn mirrors(spec: &Spec) -> [Option<f64>; 3] {
    [0, 1, 2].map(|k| {
        let lo = spec.points.iter().map(|p| p[k]).fold(f64::INFINITY, f64::min);
        let hi = spec.points.iter().map(|p| p[k]).fold(f64::NEG_INFINITY, f64::max);
        (spec.flip[k] && lo.is_finite()).then(|| (lo + hi).round())
    })
}

/// Build `spec` with bricks `grain` cells coarse: shrink the form by `grain`,
/// fit it as usual, and scale the bricks back up. Every microbrick shape can
/// be stretched by whole cells, so a scaled-up fit is as valid as a fine one;
/// it has about `grain` squared fewer bricks on a surface and is `grain`
/// times rougher.
fn build_at(spec: &Spec, grain: i32, measured: bool, threads: Threads) -> Result<Built, BuildError> {
    let g = grain.max(1) as f64;
    let coarse = coarse(spec, grain);
    // Each stage's share of a progress bar (see `progress::part`), from
    // timings of large builds (docs/performance.md, "Progress"). Making
    // the solid is a twentieth of any build. A form laid out whole is
    // measured afterwards, which takes several times as long as laying it
    // out, and the two have about half the bar each: half and not more
    // for the measuring, since a sphere too thin to be laid out is fitted
    // cell by cell in the laying out's share. Any other form is fitted
    // for the rest of the bar, less a fifth for a texture's tiles.
    use crate::progress::{part, Stage};
    let (solid, path) = part(0.0, 0.05, Stage::Shaping, || solid(&coarse, threads))?;
    let laid_out = measured && matches!(solid, Solid::Round { .. } | Solid::Pyramid { .. } | Solid::Stack { .. } | Solid::Pipe { .. });
    let fitted = if laid_out { 0.45 } else if coarse.mosaic.is_some() { 0.8 } else { 1.0 };
    let patterned = if laid_out { 0.5 } else { 1.0 };
    // A turned form is laid out two ways and the closer kept, which means
    // measuring both. Unmeasured, it is laid out one way only: what is on
    // screen during a drag may then change a little when the mouse is let
    // go, for a drag several times as quick.
    let quick = match &solid {
        Solid::Lathe { .. } if !measured => [false, true].into_iter().find_map(|short_sides| turned(&coarse, &solid, short_sides, threads)),
        _ => None,
    };
    // (a glazed form is laid out by `glass`, which tells its frame from its panes: `None` for any other)
    let glazed = if grain == 1 && quick.is_none() { part(0.05, fitted, Stage::Fitting, || crate::glass::fit(&coarse, &solid, &path, threads)) } else { None };
    let is_glazed = glazed.is_some();
    // (the hue of each of its cells, for each brick's once they are joined: see `glass::hue`)
    let (glazed, tinting) = glazed.map_or((None, None), |(built, tinting)| (Some(built), tinting));
    let mut built = match (glazed, quick) {
        (Some(glazed), _) => glazed,
        (None, Some(bricks)) => Built { seams: Vec::new(), bricks, solid: 0.0, error: 0.0, path, grain: 1, unmeasured: true, shades: Vec::new(), tints: None, colours: Vec::new(), turned: Vec::new() },
        // (a band of bricks or cobbles standing as a wall, laid on turned grids: see `walled`)
        (None, None) => match (grain == 1).then(|| part(0.05, fitted, Stage::Fitting, || walled::band_wall(&coarse, &solid, &path, threads))).flatten() {
            Some(walled) => walled,
            None => part(0.05, fitted, Stage::Fitting, || fit(&coarse, &solid, path, g, threads)),
        },
    };
    // (a mesh with nothing to show at this size says so: an empty build of it looked like a file that had not opened)
    if coarse.form == Form::Imported && built.bricks.is_empty() {
        return Err(crate::mesh::MeshError::NothingBuilt.into());
    }
    // The form's bricks before a pattern that only colours them, to be
    // measured in place of the patterned ones. A pattern's tiles cut in
    // two were measured a few percent further from a rounded form than
    // the same form plain, by the places that fall on the face two half
    // bricks share (see `report::scan`): a difference in the figure for
    // no difference in what the bricks fill. A pattern with depth (a
    // bevel, grooves, sunk mortar) does change what they fill, and is
    // measured as it is.
    let unpatterned = (grain == 1 && measured && built.unmeasured && coarse.mosaic.is_some_and(|mosaic| !mosaic.bevel)).then(|| built.bricks.clone());
    // (not a maze, which wraps its pattern along its own walls: left to
    // these, the outside of a grid maze was taken for the side of a box and
    // patterned over, in colour numbers the maze keeps for other things)
    if grain == 1 && coarse.form != Form::Maze && !is_glazed {
        part(fitted, patterned, Stage::Patterning, || {
            pattern_flat_faces(&coarse, &mut built, threads);
            pattern_side_faces(&coarse, &mut built, threads);
        });
    }
    // Whether the fit's figures are what `report::measure` finds of these
    // bricks: a turned form's, measured as it was laid out (`fitters::fit`),
    // and those measured below. The join then moves them as it moves what
    // measuring finds (`report::rejoined`).
    let mut by_report = measured && !is_glazed && built.shades.is_empty() && matches!(solid, Solid::Lathe { .. });
    // A patterned form's figures are its plain copy's, measured below; that
    // copy is joined beside the form at the join and its change counted
    // the same way, so the pattern costs no figure the plain form has not.
    let mut plain_measured: Option<Vec<CellBrick>> = None;
    let form = Probe::of(solid);
    // (a mirrored form is its own mirror image, so its bricks are held to it too)
    // (not a build laid in a pattern's colours, which name its bricks one by one)
    if built.shades.is_empty() && (coarse.symmetric || coarse.mirror.contains(&true)) && symmetrise(&mut built.bricks, &|p| form.solid.distance(p)) {
        // the fitter's own figures are for the bricks as it left them
        built.unmeasured = true;
    }
    if built.unmeasured && measured && !built.bricks.is_empty() {
        // Bricks laid out as a whole, not cell by cell against the form, come
        // with no figure for how well they fit it. Measure them against the
        // form itself. A build too large to measure that way is fitted cell
        // by cell after all, which does have its own figures.
        let (field, min, max) = match &form.solid {
            Solid::Round { field, min, max, .. } | Solid::Pyramid { field, min, max, .. } | Solid::Lathe { field, min, max, .. } => (Some(field.clone()), *min, *max),
            _ => (None, [0; 3], [0; 3]),
        };
        let plain = unpatterned.filter(|_| !built.shades.is_empty()).map(|bricks| Built { bricks, ..Built::default() });
        match part(patterned, 1.0, Stage::Measuring, || crate::report::measure(&form, plain.as_ref().unwrap_or(&built), threads)) {
            Ok((volume, wrong)) => {
                built.solid = volume;
                built.error = wrong;
                by_report = plain.is_none();
                plain_measured = plain.map(|plain| plain.bricks);
            }
            Err(e) => match field {
                Some(field) => {
                    built = fit(
                        &coarse,
                        &Solid::Volume { field, min, max },
                        std::mem::take(&mut built.path),
                        g,
                        threads,
                    )
                }
                None => return Err(e.into()),
            },
        }
        built.unmeasured = false;
    }
    // An arch's plinths, imposts and columns, beside its outline (see
    // `legs::attach`): after the arch is measured against its outline, which
    // they are not in, and before it is flipped, which takes them with it.
    // Their own volume is exact, a column's as nearly as its fit.
    if let (Form::Arch(_), Solid::Flat { axis, .. }) = (coarse.form, &form.solid) {
        if let Some(stance) = legs::stance(&coarse, &built.path, *axis) {
            let added = legs::attach(&coarse, &stance, &mut built, is_glazed, threads);
            built.solid += added;
        }
    }
    let flips = mirrors(&coarse);
    let flip = |bricks: &mut [CellBrick]| {
        for (k, twice) in flips.iter().enumerate() {
            let Some(twice) = twice else { continue };
            for b in bricks.iter_mut() {
                b.min[k] = *twice as i32 - b.min[k] - b.ext[k];
                // each corner of the box changes ends along this axis
                b.mask = crate::shapes::mirror_mask(b.mask, k);
                b.special = b.special.mirrored(k);
            }
        }
    };
    flip(&mut built.bricks);
    for (k, twice) in flips.iter().enumerate() {
        let Some(twice) = twice else { continue };
        for p in &mut built.path {
            p[k] = twice - p[k];
        }
        // (a part on a grid of its own: the grid mirrored, and its bricks within it, see `curved::Turned::mirrored`)
        for part in &mut built.turned {
            *part = part.mirrored(k, *twice);
        }
    }
    // Alike neighbours joined into one brick, whichever pass laid them
    // (`fit_volume::join`): the solid is the same cell for cell, in fewer
    // bricks. After the mirror, so a flipped form is joined as it stands,
    // and before the scale-up, so the limit is in this spec's cells. Placed
    // bricks never come here (`try_build`), and are never joined: they are
    // the bricks someone chose. Nor a landscape's: it is laid tile by tile
    // and kept between builds (`grass::kept`), so that a touch of the brush
    // lays again only the tiles it reaches, and its bricks are the lawn's
    // own (`spec::lawn`); a brick joined across two tiles would tie them.
    // A measured fit keeps its figures, which are of the room the bricks
    // fill and not of how many there are; but where they are what measuring
    // the bricks finds, they are moved by what measuring them joined finds
    // otherwise (`report::rejoined`), at the form's place before the flip.
    // A glazed form's bricks each take the hue of their middle cell, as a
    // stretched ramp takes its colour (see `glass::hue`), and carry it
    // through the join beside their colour numbers, no part of what makes
    // two alike: the volume of each hue before and after shows whether the
    // join joined bricks of two hues, which another colour might have kept
    // apart. (A glazed form is always joined: it is never Bricks or a
    // Landscape.)
    let mut hued = tinting.as_ref().map(|t| {
        let numbers = t.numbers(&built.bricks, &flips);
        (t.tally(&built.bricks, &numbers), numbers)
    });
    if !matches!(coarse.form, Form::Bricks | Form::Landscape) {
        let before = (by_report && !built.bricks.is_empty()).then(|| built.bricks.clone());
        // (a piece of furniture too: its lamps are found by place, `placed`)
        // (a window drawn from a picture: its glass is joined a colour at a time as it is laid, and a shade is not
        // its colour, so its bricks are set apart and only those coloured by their shade alone, the frame and an
        // arch's legs added since its glass was laid, are joined here; see `glass::TINTED`)
        let mut apart: Vec<(CellBrick, u8, Option<[u8; 3]>, u32)> = Vec::new();
        if !built.colours.is_empty() {
            built.colours.resize(built.bricks.len(), None);
            let mut kept = 0;
            for i in 0..built.bricks.len() {
                let number = hued.as_ref().map_or(0, |(_, numbers)| numbers[i]);
                if built.colours[i].is_some() {
                    apart.push((built.bricks[i], built.shades[i], built.colours[i], number));
                    continue;
                }
                (built.bricks[kept], built.shades[kept]) = (built.bricks[i], built.shades[i]);
                if let Some((_, numbers)) = hued.as_mut() {
                    numbers[kept] = number;
                }
                kept += 1;
            }
            built.bricks.truncate(kept);
            built.shades.truncate(kept);
            if let Some((_, numbers)) = hued.as_mut() {
                numbers.truncate(kept);
            }
        }
        match hued.as_mut() {
            Some((_, numbers)) => {
                let mut shaded: Vec<(u8, u32)> = built.shades.iter().copied().zip(numbers.iter().copied()).collect();
                crate::fit_volume::join_alike(&mut built.bricks, &mut shaded, coarse.max_ext, &mut built.seams);
                (built.shades, *numbers) = shaded.into_iter().unzip();
            }
            None => _ = crate::fit_volume::join_alike(&mut built.bricks, &mut built.shades, coarse.max_ext, &mut built.seams),
        }
        if !built.colours.is_empty() {
            built.colours = vec![None; built.bricks.len()];
            for (brick, shade, colour, number) in apart {
                built.bricks.push(brick);
                built.shades.push(shade);
                built.colours.push(colour);
                if let Some((_, numbers)) = hued.as_mut() {
                    numbers.push(number);
                }
            }
        }
        if let Some(mut before) = before {
            let mut after = built.bricks.clone();
            flip(&mut before);
            flip(&mut after);
            built.error += crate::report::rejoined(&form, &before, &after)? as f64 / (fit_volume::K * fit_volume::K * fit_volume::K) as f64;
        }
        // (the plain copy is at the form's place already; it is joined as the
        // form is, flipped, and measured back where it was)
        if let Some(before) = plain_measured.filter(|plain| !plain.is_empty()) {
            let mut after = before.clone();
            flip(&mut after);
            crate::fit_volume::join_alike(&mut after, &mut Vec::<u8>::new(), coarse.max_ext, &mut Vec::new());
            flip(&mut after);
            built.error += crate::report::rejoined(&form, &before, &after)? as f64 / (fit_volume::K * fit_volume::K * fit_volume::K) as f64;
        }
    }
    if let (Some(tinting), Some((before, numbers)), Some(glass)) = (tinting, hued, coarse.glass) {
        let after = tinting.tally(&built.bricks, &numbers);
        built.tints = tinting.tints(numbers, &before, &after, &glass.clamped(), &built.shades).map(std::sync::Arc::new);
    }
    for b in &mut built.bricks {
        b.min = b.min.map(|v| v * grain);
        b.ext = b.ext.map(|v| v * grain);
    }
    for s in &mut built.seams {
        s.1 *= grain;
    }
    for p in &mut built.path {
        *p *= g;
    }
    if grain != 1 {
        built.turned = built.turned.iter().map(|part| part.scaled(grain)).collect();
    }
    built.solid *= g * g * g;
    built.error *= g * g * g;
    built.grain = grain;
    Ok(built)
}

/// Whether a box of `sides` cells may be built under a limit of `most`
/// cells ([`Spec::most_cells`]).
///
/// Past the usual limit, the memory the fitters will want for so many
/// cells (three bytes a cell: the volume fitter's byte, and glass's two
/// more) is asked of the computer first and given straight back. A limit
/// the user has raised as far as they like then meets a computer without
/// the memory here, in a moment, as [`BuildError::OutOfMemory`], and not
/// as an allocation that fails part of the way through the build, which
/// stops the program (<https://doc.rust-lang.org/std/alloc/fn.handle_alloc_error.html>).
/// It is not asked within the usual limit, which every computer the
/// editor runs on has (some 100 MB), so a usual build costs nothing more.
/// Asking and giving back is a reservation the system makes without
/// touching the memory, microseconds even for gigabytes; it is a probe
/// and not a promise, since other programs may take the memory between.
pub(crate) fn check_size(sides: &[i64], most: i64) -> Result<(), BuildError> {
    let cells: i64 = sides.iter().map(|s| (*s).max(1)).fold(1i64, |a, b| a.saturating_mul(b));
    if sides.iter().any(|s| !(0..=100_000).contains(s)) || cells > most {
        return Err(BuildError::TooLarge { cells, most });
    }
    if cells > USUAL_MOST_CELLS {
        let bytes = (cells as u64).saturating_mul(BYTES_A_CELL);
        let mut probe: Vec<u8> = Vec::new();
        if usize::try_from(bytes).map_or(true, |bytes| probe.try_reserve_exact(bytes).is_err()) {
            return Err(BuildError::OutOfMemory { cells, bytes });
        }
    }
    Ok(())
}

/// What a build holds for each cell of its box at the most: the volume
/// fitter's shape byte, and glass's two more (see `glass::Laid`).
const BYTES_A_CELL: u64 = 3;

#[cfg(test)]
mod tests;
