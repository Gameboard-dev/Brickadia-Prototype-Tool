//! From a description of a form to its bricks.
//!
//! A [`Spec`] is everything the editor lets a player change. [`build`] turns
//! it into a curve, the curve into a solid, and the solid into bricks, picking
//! the planar fitter whenever the form is a flat outline pushed straight
//! through the grid (it can stretch wedges; the volume fitter cannot yet).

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
/// `pillar::settle` and `legs::settle`), or a bench's bevelled cushions
/// flat where ramps are turned off (`furniture::settle`), or a stained
/// form's picture where none can be drawn, or a spline's glass where it
/// cannot be glazed (`glass::settle`); `None` where nothing changed.
/// What the editor and MCP call before a form is built, so that a setting
/// never shows an order its bricks are not.
pub fn settle_orders(spec: &mut Spec) -> Option<String> {
    match spec.form {
        Form::Pillar => crate::pillar::settle(&mut spec.pillar, 2.0 * spec.radius),
        Form::Arch(_) => legs::settle(spec),
        Form::Furniture => crate::furniture::settle(&mut spec.furniture, spec.wedges),
        _ => None,
    }
    // (glass, on any form that takes it: a picture where none can be drawn, a spline that cannot be glazed; see `glass::settle`)
    .or_else(|| crate::glass::settle(spec))
}

// Why a form could not be built, as an enum that automatic brick size can
// tell apart without reading words.
mod error;
pub use error::{grouped, BuildError};

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Form {
    /// 3 points: the circular arc through them (`closed`: the whole circle)
    Arc,
    /// 1 point: a circle of `radius` about it, facing axis `plane`
    Circle,
    /// 2 points: an arch springing from them. A Conic arch has 3: a foot,
    /// its control point, the other foot, its weight the second of
    /// `weights` (see [`ArchType::Conic`]); with 2, it is the parabola of
    /// its rise.
    Arch(ArchType),
    /// 2 or more points: a smooth curve through all of them
    Spline,
    /// 2 or more points: a curve pulled towards them by `weights`. The
    /// Spline form's Bézier mode, saved as `spline pulled`: it was a form of
    /// its own until 2026-11-18, when the user had it made a mode of Spline,
    /// with no Closed (see `report::spec_text`).
    Bezier,
    /// 1 point: a sphere of `radius` about it, scaled by `stretch`
    Sphere,
    /// 2 or more points: a profile spun about the vertical through the first
    Revolve,
    /// 1 point, the middle of its base: a pyramid `radius` to each side of
    /// it (scaled by `stretch` along x and y) and `rise` tall
    Pyramid,
    /// 1 point, its middle: a box `radius` to each side of it, scaled by
    /// `stretch` along each axis. A cube until it is stretched; a floor or
    /// a wall when one length is made short.
    Cube,
    /// 1 point, the foot of its trunk: the tree `tree` describes, `rise`
    /// tall and reaching `radius` to each side
    Tree,
    /// 2 or more points, the line or outline it lies along (or 1, a strip
    /// along x): the lawn `grass` describes, its blades `rise` tall,
    /// reaching `radius` to each side of its line, over ground its `pulls`
    /// shape (see [`crate::grass`]). Grass was a kind of `Tree` until
    /// 2026-11-18, when the user made it a form of its own.
    Landscape,
    /// 1 point, its middle: the furniture `furniture` describes, filling
    /// the box a `Cube` of the same `radius` and `stretch` would fill
    Furniture,
    /// 1 point, the middle of its floor: the maze `maze` describes,
    /// `radius` to the middle of its outside wall, with walls `thick`
    /// through and `rise` tall
    Maze,
    /// 1 point, the middle of the underside of its box: the mesh `import`
    /// names, `radius` from the middle of its box to each end of its
    /// longest side; `fill` for solid, or a shell `thick` through
    Imported,
    /// 1 point, the middle of its foot: the pillar `pillar` describes,
    /// `radius` its lower radius and `rise` its column's height (`None` for
    /// its order's own); a colonnade of them in a row along x, its middle
    /// at the point (see [`crate::pillar`]).
    Pillar,
    /// Game bricks placed one at a time, each where it was put: `bricks`
    /// (see [`crate::bricks`]). Nothing is fitted; its one point is not
    /// read. It joins nothing and nothing joins it (the user, 2026-11-18).
    Bricks,
}

/// Every form, the arch standing for all its types and the spline for both
/// its modes (`Form::Bezier` is its Bézier mode).
pub const FORMS: [Form; 15] = [Form::Arc, Form::Circle, Form::Arch(ArchType::Round), Form::Spline, Form::Sphere, Form::Revolve, Form::Pyramid, Form::Cube, Form::Tree, Form::Landscape, Form::Furniture, Form::Maze, Form::Imported, Form::Pillar, Form::Bricks];

/// How automatic mode chooses a form's brick size (see `build_upright`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Sizing {
    /// Single microbricks, whatever brick size is asked for: furniture. Its
    /// boards are a whole number of cells thick and it is exact as it
    /// stands, so a coarser lattice has nothing to save: shrunk and scaled
    /// back up, a board 2 thick on bricks of 3 would be 3 thick or gone,
    /// which is another piece of furniture and not a rougher fit of this
    /// one. Fewer bricks come from fewer books.
    Always1,
    /// Single microbricks when the size is automatic: a maze. Its walls are
    /// a few cells thick and its corridors are sized to be walked down, so
    /// at a coarser size the walls are another thickness and the corridors
    /// another width: a different maze. Fewer bricks come from fewer rings.
    ///
    /// Except that one of more hedge than may be built at single
    /// microbricks ([`BuildError::TooMuchHedge`]) is built at the finest
    /// size it can be. Refused, it stopped answering: with hedge walls the
    /// thickness and the ring gap moved their sliders past some point and
    /// the maze did not change, the last one that could be built standing
    /// there still. A hedge has no exact thickness to lose, and its
    /// corridors keep their width to within a brick of the larger size.
    /// (An arch built as hedge is sized so too: see [`Spec::hedged`].)
    Finest,
    /// The finest size that is not refused as too large
    /// ([`BuildError::TooLarge`]): a plant. Its boughs, twigs and leaflets
    /// are a cell or two thick, and at a coarser size they are gone and
    /// what is left is a trunk in a cloud; fewer bricks come from a smaller
    /// plant or a brick size asked for. But a plant too large for single
    /// microbricks, refused, stopped growing: past some height the slider
    /// moved and the plant did not. A plant that large has parts thick
    /// enough to come through at the coarser size.
    FinestAllowed,
    /// From coarse to fine, the finest whose brick count is within the
    /// budget, held to `Spec::coarsest_grain`: every other form.
    Budget,
}

/// What the rest of the library needs to know of a form apart from how it
/// is built, in one place: a new form is a compile error in
/// [`Form::facts`] until each is given. They were kept apart (the save
/// word in the reader and the writer, the points in each arm of
/// `solid`, the sizing in `build_upright`'s `if` chain, flatness in
/// a list in `coarsest_grain`), where a form left out of one list was
/// silently given the others' rule.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FormFacts {
    /// Its word in a save. An arch's is followed by its type's.
    pub word: &'static str,
    /// The fewest points it is built from.
    pub points: usize,
    pub sizing: Sizing,
    /// Whether it is a flat outline pushed through the grid, so that a
    /// brick size must divide its depth (unless it is built as a round
    /// tube, which has no depth of its own).
    pub flat: bool,
}

impl Form {
    /// The facts of this form (see [`FormFacts`]).
    pub fn facts(self) -> FormFacts {
        use Sizing::*;
        let (word, points, sizing, flat) = match self {
            Form::Arc => ("arc", 3, Budget, true),
            Form::Circle => ("circle", 1, Budget, true),
            Form::Arch(_) => ("arch", 2, Budget, true),
            Form::Spline => ("spline", 2, Budget, true),
            // (Spline's Bézier mode, saved under its word: see `Form::Bezier`)
            Form::Bezier => ("spline", 2, Budget, true),
            Form::Sphere => ("sphere", 1, Budget, false),
            Form::Revolve => ("revolve", 2, Budget, false),
            Form::Pyramid => ("pyramid", 1, Budget, false),
            // (flat as it always was: its brick size divides its `depth`, which a cube does
            // not read. A solid cube is one brick at any size, so this changes nothing for
            // one; for a hollow one it may hold the size down. Left for a measurement.)
            Form::Cube => ("cube", 1, Budget, true),
            // (a bush or a flower is a tree of another kind)
            Form::Tree => ("tree", 1, FinestAllowed, false),
            // (laid out cell by cell and its bricks exactly, as when it was a plant)
            Form::Landscape => ("landscape", 1, FinestAllowed, false),
            Form::Furniture => ("furniture", 1, Always1, false),
            Form::Maze => ("maze", 1, Finest, false),
            Form::Imported => ("imported", 1, Budget, false),
            // (single microbricks when the size is automatic, as a maze: a
            // pillar's mouldings and flutes are a cell or two, and coarser
            // they are another pillar, not a rougher fit of this one)
            Form::Pillar => ("pillar", 1, Finest, false),
            Form::Bricks => ("bricks", 1, Always1, false),
        };
        FormFacts { word, points, sizing, flat }
    }
}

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
    pub wedges: bool,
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
    /// What a brick costs in cells of disagreement; see the fitters'
    /// `brick_cost`. 0 fits as closely as possible, whatever the count.
    pub simplify: f64,
    /// Brick size: the form is fitted on a lattice this many cells coarse, so
    /// every brick is a multiple of it. 0 picks the finest size whose brick
    /// count is within `budget`.
    pub grain: i32,
    /// most bricks wanted when `grain` is 0
    pub budget: usize,
    pub max_ext: i32,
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
            wedges: true,
            flip: [false; 3],
            symmetric: false,
            mirror: [false; 3],
            turned: UPRIGHT,
            grid: [0.0, 0.0, 0.0, 1.0],
            grid_at: [0.0; 3],
            on_grid: 0,
            pulls: Vec::new(),
            pull_reach: 8.0,
            stones: None,
            mosaic: None,
            glass: None,
            blend: None,
            carve: false,
            hedge: false,
            tree: crate::tree::Tree::of(crate::tree::Kind::Pine),
            grass: crate::grass::Grass::default(),
            furniture: crate::furniture::Furniture::of(crate::furniture::Kind::Bookcase),
            maze: crate::maze::Maze::default(),
            import: crate::mesh::Import { colours: crate::mesh::form::USUAL_COLOURS, ..crate::mesh::Import::default() },
            pillar: crate::pillar::Pillar::default(),
            legs: None,
            bricks: Default::default(),
            simplify: 0.0,
            grain: 1,
            budget: 2500,
            max_ext: 80,
            most_cells: USUAL_MOST_CELLS,
        }
    }
}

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
}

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
/// ([`Spec::most_cells`], checked per form at the brick size it is built at) and
/// the brick budget, so a form inside this span may still be refused as
/// too many cells, with a message that says so. A plant 2000 tall builds,
/// in coarser bricks (see `Sizing::FinestAllowed`).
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
pub const MOST_TOUCHES: usize = 240;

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
    let mut built = build_upright(spec, measured, threads)?;
    let turn = Turn::of(&spec.snapped());
    if !turn.is_none() {
        built.bricks = built.bricks.iter().map(|b| turn.brick(b)).collect();
        built.path = built.path.iter().map(|p| turn.point(*p)).collect();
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
    if spec.grain > 0 {
        return build_at(spec, spec.grain.min(GRAINS[GRAINS.len() - 1]), measured, threads);
    }
    // A pattern of tiles is laid at single microbricks whatever the budget.
    // A tile is one brick, so a pattern's detail is its brick count: a rug
    // 240 by 160 is some twenty thousand bricks, and kept within a budget
    // of 2,500 it was built three times coarser, with every flower a blot.
    // A larger brick can still be asked for by name (the case above). The
    // budget is there to keep a solid form from being more bricks than it
    // needs, and a pattern needs every one of its.
    if spec.mosaic.is_some() {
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
            return fine;
        }
        Sizing::FinestAllowed => {
            // (the last size's refusal, if every size is refused, is the one to tell)
            for &grain in &GRAINS[..GRAINS.len() - 1] {
                match build_at(spec, grain, measured, threads) {
                    // (nor more memory than the computer gives, where the limit has been raised past it: larger bricks are fewer cells)
                    Err(BuildError::TooLarge { .. } | BuildError::OutOfMemory { .. }) => {}
                    other => return other,
                }
            }
            return build_at(spec, GRAINS[GRAINS.len() - 1], measured, threads);
        }
        Sizing::Always1 | Sizing::Budget => {}
    }
    // Automatic brick size: from coarse to fine, keep the finest that is
    // within budget. Coarse to fine because a fit `g` times coarser has about
    // g cubed fewer cells to look at, so every size tried on the way down
    // costs less than the one finally kept; fine to coarse would start with
    // the most expensive fit and usually throw it away.
    let mut best: Option<Built> = None;
    let mut last_error = None;
    let limit = spec.snapped().coarsest_grain();
    let tried: Vec<i32> = GRAINS.iter().rev().copied().filter(|g| *g <= limit).collect();
    // Each size's share of a progress bar. A size `g` times finer looks
    // at `g` cubed as many cells, and its share is in proportion. The
    // sizes still to come are those up to the first that would be over
    // budget, if its bricks grow from the last size's as a surface does,
    // with the square of how much finer it is: past that one the loop
    // stops. Without shares, the coarsest size filled the bar in a tenth
    // of the time; with shares for every size, a mesh kept at the
    // coarsest size never moved it. The first size has no count to go by
    // and is given a third at least.
    let weight = |g: i32| 1.0 / (g * g * g) as f64;
    let (mut from, mut last) = (0.0, None);
    for (k, &grain) in tried.iter().enumerate() {
        let ahead = match last {
            Some((bricks, was)) => tried[k..].iter().position(|g| bricks as f64 * (was as f64 / *g as f64).powi(2) > spec.budget as f64).map_or(tried.len(), |at| k + at + 1),
            None => tried.len(),
        };
        let share = weight(grain) / tried[k..ahead].iter().map(|g| weight(*g)).sum::<f64>();
        let to = from + (1.0 - from) * if k == 0 { share.max(1.0 / 3.0) } else { share };
        let at = crate::progress::part(from, to, crate::progress::Stage::Shaping, || build_at(spec, grain, measured, threads));
        from = to;
        if let Ok(built) = &at {
            last = Some((built.bricks.len(), grain));
        }
        match at {
            Ok(built) if built.bricks.is_empty() => {} // too coarse to hold the form at all
            Ok(built) => {
                let over = built.bricks.len() > spec.budget;
                if over && best.is_some() {
                    break;
                }
                best = Some(built);
                if over {
                    break; // even the coarsest size allowed is over budget: it is the closest there is
                }
            }
            Err(e) => last_error = Some(e),
        }
    }
    best.ok_or_else(|| last_error.unwrap_or_else(|| "the form is too small to build".into()))
}

/// The brick sizes automatic mode chooses among.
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

    /// The largest brick size automatic mode may use.
    ///
    /// A wall has to be at least two bricks thick: measured on a shell 2
    /// thick, bricks 2 across left a third of its volume wrong, because the
    /// wall then straddles the bricks and half-fills each. A round solid
    /// needs four across (a ring too: see [`RING_BRICKS_ACROSS`]). And a
    /// flat form's depth must be a whole number of bricks, or coarsening
    /// would change how deep it is. Past these limits the brick count would
    /// fall only because the form was no longer being built, so automatic
    /// mode stops and reports that it is over budget.
    fn coarsest_grain(&self) -> i32 {
        let limit = match self.form {
            Form::Sphere if self.fill => self.radius * self.stretch.min_element() / 4.0,
            // a pyramid is exact at any size: nothing is gained by coarser bricks
            Form::Pyramid => 1.0,
            Form::Circle if self.tube && !self.fill => self.thick / RING_BRICKS_ACROSS,
            Form::Revolve if self.fill => f64::INFINITY,
            Form::Sphere | Form::Revolve => self.thick / 2.0,
            // (a mesh has no thinnest part that is known of: filled, any size may be tried, and the budget decides)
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
    coarse.pulls = spec.pulls.iter().map(|(at, by)| (*at / g, *by / g)).collect();
    coarse.pull_reach /= g;
    coarse.stones = spec.stones.map(|s| crate::pattern::Stones { size: s.size / g, gap: s.gap / g, ..s });
    coarse.legs = spec.legs.map(|l| Legs { ground: l.ground / g, plinth: (l.plinth as f64 / g).round() as i32, ..l });
    coarse.depth = ((spec.depth as f64 / g).round() as i32).max(1);
    coarse.max_ext = (spec.max_ext / grain.max(1)).max(1);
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

/// Lay a form's pattern on whatever of it is flat, where the form is not
/// flat all over: a disc with a rounded rim, a band built as a round tube
/// that is broad enough to have a flat top. Does nothing to a build that
/// has its pattern already, or has none to lay.
///
/// A pattern is tiles pushed straight through the form, so it can be laid
/// wherever the form is whole bricks from one face to the other: there
/// the two faces are flat and level, and a tile pushed through shows on
/// both. Seen along each of the three axes in turn, a column of cells is
/// such a place if unsloped bricks fill it from the form's lowest cell to
/// its highest that way. The axis with the most such columns is the one
/// the pattern is laid along. The bricks of those columns are taken out
/// and the pattern laid in their place; a brick that lies partly in them
/// is cut down to the columns that are not. Everything else (the sloped
/// bricks of a rounded rim, and whatever is under or over them) is left
/// as it was fitted, in the pattern's ground colour.
///
/// A pattern wrapped onto a curved surface was built and taken out. The
/// form's bricks were kept as fitted and each given the pattern's colour
/// at its place on a sheet laid over the form. A sloped brick is one
/// colour, and a curved form's are large and stretched (a sphere's are
/// corner pieces 2 cells by 3 by 10, which cannot be cut smaller without
/// changing the surface), so a pattern's lines fell on brick edges that
/// do not follow them: saw teeth for courses of bricks on a dome,
/// fragments for a rug. Carrying the lines would need the surface cut
/// into bricks a cell across, which is many times the bricks and gives
/// up the smooth fit the sloped bricks are there for.
fn pattern_flat_faces(spec: &Spec, built: &mut Built, threads: Threads) {
    let Some(mosaic) = &spec.mosaic else { return };
    if !built.shades.is_empty() || built.bricks.is_empty() {
        return;
    }
    // (fewer flat cells than this is a seam and not a face)
    const LEAST_FACE: usize = 16;
    let mut best: Option<(usize, i32, i32, Vec<(i32, i32)>)> = None;
    for axis in 0..3 {
        let (ua, va) = match axis {
            0 => (1, 2),
            1 => (0, 2),
            _ => (0, 1),
        };
        let low = built.bricks.iter().map(|b| b.min[axis]).min().unwrap_or(0);
        let high = built.bricks.iter().map(|b| b.min[axis] + b.ext[axis]).max().unwrap_or(0);
        // for each column: how many of its cells unsloped bricks fill, or `None` once a sloped brick is in it
        let mut columns: std::collections::HashMap<(i32, i32), Option<i32>> = std::collections::HashMap::new();
        for brick in &built.bricks {
            for v in brick.min[va]..brick.min[va] + brick.ext[va] {
                for u in brick.min[ua]..brick.min[ua] + brick.ext[ua] {
                    let filled = columns.entry((u, v)).or_insert(Some(0));
                    *filled = if brick.mask == CUBE { filled.map(|cells| cells + brick.ext[axis]) } else { None };
                }
            }
        }
        let mut flat: Vec<(i32, i32)> = columns.into_iter().filter(|(_, filled)| *filled == Some(high - low)).map(|(column, _)| column).collect();
        flat.sort_by_key(|(u, v)| (*v, *u));
        if flat.len() >= LEAST_FACE && best.as_ref().is_none_or(|(_, _, _, most)| flat.len() > most.len()) {
            best = Some((axis, low, high, flat));
        }
    }
    let Some((axis, low, high, flat)) = best else { return };
    let (ua, va) = match axis {
        0 => (1, 2),
        1 => (0, 2),
        _ => (0, 1),
    };
    let within: std::collections::HashSet<(i32, i32)> = flat.iter().copied().collect();
    let mut bricks: Vec<CellBrick> = Vec::with_capacity(built.bricks.len());
    for brick in &built.bricks {
        let columns = || (brick.min[va]..brick.min[va] + brick.ext[va]).flat_map(|v| (brick.min[ua]..brick.min[ua] + brick.ext[ua]).map(move |u| (u, v)));
        if !columns().any(|column| within.contains(&column)) {
            bricks.push(*brick);
            continue;
        }
        // (only an unsloped brick can lie in a flat column) what of it is in other columns stays, as rows of cells
        for v in brick.min[va]..brick.min[va] + brick.ext[va] {
            let mut run: Option<CellBrick> = None;
            for u in brick.min[ua]..brick.min[ua] + brick.ext[ua] {
                if within.contains(&(u, v)) {
                    bricks.extend(run.take());
                    continue;
                }
                run = Some(match run {
                    Some(mut row) => {
                        row.ext[ua] += 1;
                        row
                    }
                    None => {
                        let (mut min, mut ext) = (brick.min, brick.ext);
                        (min[ua], min[va], ext[ua], ext[va]) = (u, v, 1, 1);
                        CellBrick { special: Special::NONE, mask: CUBE, min, ext }
                    }
                });
            }
            bricks.extend(run);
        }
    }
    let mut shades = vec![0u8; bricks.len()];
    // (the threads are for the tiles drawn on each face, see `pattern::drawn`: finding the faces is done here, on one)
    let opts = fit_planar::Opts { brick_cost: 0.0, max_ext: spec.max_ext, wedges: spec.wedges, threads };
    let laid_from = bricks.len();
    crate::pattern::lay_mosaic_on(&flat, mosaic, axis, low, high - low, &opts, &mut bricks, &mut shades);
    sink_back_face(mosaic, axis, low, high - low, laid_from, &mut bricks, &mut shades);
    (built.bricks, built.shades) = (bricks, shades);
}

/// Sink the mortar of the face opposite a pattern's top, as the laying
/// sinks it at the top (see [`mortar_sunk`]).
///
/// A pattern is tiles pushed through cells `w0..w0 + depth` along `axis`,
/// and the laying cuts its sunk mortar into the high end only. Where the
/// form is 3 or more deep (so a cell of mortar is left between the two
/// sunk faces), the pattern's own mortar bricks, those laid from
/// `laid_from` on in the ground colour 0, are cut a cell short at the low
/// end too. Not the form's other bricks of colour 0, a rounded rim among
/// them, which are no mortar. Called wherever a pattern is laid through a
/// form: a flat form's top (`pattern_flat_faces`) and a box or band's
/// layout (`fit`), which a cube takes.
fn sink_back_face(mosaic: &crate::pattern::Mosaic, axis: usize, w0: i32, depth: i32, laid_from: usize, bricks: &mut Vec<CellBrick>, shades: &mut Vec<u8>) {
    if !mortar_sunk(mosaic) || depth < 3 {
        return;
    }
    let mut kept = 0;
    for n in 0..bricks.len() {
        let (mut brick, shade) = (bricks[n], shades[n]);
        if n >= laid_from && shade == 0 && brick.min[axis] == w0 && even_along(brick.mask, axis) {
            if brick.ext[axis] == 1 {
                continue;
            }
            (brick.min[axis], brick.ext[axis]) = (w0 + 1, brick.ext[axis] - 1);
        }
        (bricks[kept], shades[kept]) = (brick, shade);
        kept += 1;
    }
    bricks.truncate(kept);
    shades.truncate(kept);
}

/// Whether a pattern's mortar is sunk below its bricks or stones (see
/// `pattern::Mosaic::sunk`), which is cut into every face of a form and
/// not only its top: the user found a box with a sunk top and flat sides
/// half done (2026-11-18).
fn mortar_sunk(mosaic: &crate::pattern::Mosaic) -> bool {
    mosaic.sunk && mosaic.mortar && matches!(crate::pattern::STYLES.get(mosaic.style).map(|s| s.name), Some("bricks" | "cobblestone"))
}

/// A solid box whose pattern has its mortar sunk, built as what such a
/// thing is: a core of mortar one cell in from every face, and over it a
/// shell one cell deep of the pattern's bricks or stones alone. Where the
/// pattern has mortar the shell has a gap, and the core shows through a
/// cell down. Returns whether the build was such a box and was rebuilt.
///
/// Laying the pattern through the box and again on each side gave every
/// face a pattern of its own: their courses and joints stopped at the
/// edges, and the mortar of one face ran on past an edge into the next.
/// The user asked for the mortar to be one cube (2026-11-18). With a
/// core, every face, edge and corner sinks its mortar by one rule, and
/// the core is a handful of bricks where the mortar's joints were
/// hundreds.
///
/// The six faces take the pattern on their whole area, the top and
/// bottom first: a cell on an edge or a corner is the first face's. The
/// sides start their courses at the same place, the box's lowest corner,
/// so a course of one side meets the same course round the corner.
fn sunk_box(spec: &Spec, mosaic: &crate::pattern::Mosaic, built: &mut Built, threads: Threads) -> bool {
    // (a solid box: a hollow one or a frame keeps its faces as they were laid. Known by the form, since its bricks have had the mortar of a face cut out already.)
    if !mortar_sunk(mosaic) || spec.form != Form::Cube || !spec.fill || !spec.pulls.is_empty() {
        return false;
    }
    let Some((lo, hi)) = crate::shapes::bounds(&built.bricks) else { return false };
    let size = [0, 1, 2].map(|k| hi[k] - lo[k]);
    // (and with room for a core)
    if size.iter().any(|v| *v < 3) {
        return false;
    }
    let limit = spec.max_ext.max(1);
    let (mut bricks, mut shades): (Vec<CellBrick>, Vec<u8>) = (Vec::new(), Vec::new());
    // the core, in as few bricks as the longest brick allows
    let pieces = |from: i32, to: i32| (from..to).step_by(limit as usize).map(move |at| (at, (to - at).min(limit)));
    for (z, d) in pieces(lo[2] + 1, hi[2] - 1) {
        for (y, h) in pieces(lo[1] + 1, hi[1] - 1) {
            for (x, w) in pieces(lo[0] + 1, hi[0] - 1) {
                bricks.push(CellBrick { special: Special::NONE, mask: CUBE, min: [x, y, z], ext: [w, h, d] });
                shades.push(0);
            }
        }
    }
    // the shell: each face's pattern without its mortar, cut where a face before it has a cell
    let opts = fit_planar::Opts { brick_cost: 0.0, max_ext: spec.max_ext, wedges: spec.wedges, threads };
    let flat_pattern = crate::pattern::Mosaic { bevel: false, sunk: false, ..*mosaic };
    let mut taken: std::collections::HashSet<[i32; 3]> = std::collections::HashSet::new();
    for axis in [2, 0, 1] {
        let (ua, va) = plane_axes(axis);
        let flat: Vec<(i32, i32)> = (lo[va]..hi[va]).flat_map(|v| (lo[ua]..hi[ua]).map(move |u| (u, v))).collect();
        for layer in [hi[axis] - 1, lo[axis]] {
            let (mut face, mut colours) = (Vec::new(), Vec::new());
            crate::pattern::lay_mosaic_on(&flat, &flat_pattern, axis, layer, 1, &opts, &mut face, &mut colours);
            let mut this_face: Vec<[i32; 3]> = Vec::new();
            let mut loose: Vec<(CellBrick, u8)> = Vec::new();
            for (brick, colour) in face.into_iter().zip(colours) {
                if colour == 0 {
                    continue;
                }
                let cells: Vec<[i32; 3]> = brick.cells().collect();
                if !cells.iter().any(|cell| taken.contains(cell)) {
                    this_face.extend(cells);
                    bricks.push(brick);
                    shades.push(colour);
                } else if brick.mask == CUBE {
                    // (a brick running over an edge another face has: what of it is this face's own, a cell at a time, joined again below)
                    for cell in cells.into_iter().filter(|cell| !taken.contains(cell)) {
                        this_face.push(cell);
                        loose.push((CellBrick { special: Special::NONE, mask: CUBE, min: cell, ext: [1; 3] }, colour));
                    }
                }
            }
            for (brick, colour) in crate::pattern::joined(loose, limit) {
                bricks.push(brick);
                shades.push(colour);
            }
            taken.extend(this_face);
        }
    }
    (built.bricks, built.shades) = (bricks, shades);
    true
}

/// Whether a brick's shape is the same all along `axis`: a box, or a
/// piece whose slope lies across the axis. Such a brick can be made a
/// cell shorter along the axis and still be the same shape.
fn even_along(mask: u8, axis: usize) -> bool {
    (0..8u8).all(|c| (mask >> c & 1) == (mask >> (c ^ (1 << axis)) & 1))
}

/// Lay a patterned form's pattern on its flat sides too.
///
/// A pattern is tiles pushed through a form one way, so it shows on the
/// two faces across that way and, on the form's sides, only as the tiles'
/// ends: stripes. On a floor a cell or two deep that is all a side is.
/// On a box with some height the sides are faces of their own, and want
/// the pattern as much as the top does.
///
/// So where the form's outermost layer of cells, either of the other two
/// ways, is whole bricks open to the air over at least half the form's
/// length each way (and four cells at the least), that layer is taken off
/// and the pattern laid there in its place, one cell deep, seen from that
/// side. A box has four such sides. A disc has none: its rim is a curve,
/// and the short flat steps a curve is built of are not faces. The top and
/// bottom cells of the form are left to the pattern that runs through
/// it, so that the top face's own edge is not overwritten by a side's.
/// A cell in a corner, open two ways, goes to whichever side is taken
/// first.
///
/// Which cells are open is asked of a grid of every cell the form fills,
/// one bit apiece: a brick's neighbours are not otherwise to be found
/// without searching every other brick. A form too large for such a grid
/// to be reasonable keeps its sides as they are.
fn pattern_side_faces(spec: &Spec, built: &mut Built, threads: Threads) {
    let Some(mosaic) = &spec.mosaic else { return };
    if built.shades.len() != built.bricks.len() || built.bricks.is_empty() {
        return;
    }
    if sunk_box(spec, mosaic, built, threads) {
        return;
    }
    // the least a side must be each way to be a face, and the most cells a form may fill for its sides to be looked for
    const LEAST_SIDE: i32 = 4;
    const MOST_CELLS: i64 = 1 << 26;
    // (`else` cannot be taken: there are bricks, as asked above)
    let Some((lo, hi)) = crate::shapes::bounds(&built.bricks) else { return };
    let size = [0, 1, 2].map(|k| (hi[k] - lo[k]) as i64);
    if size.iter().product::<i64>() > MOST_CELLS {
        return;
    }
    // The way the pattern runs through the form: the way most of its
    // bricks run from one face to the other, or to a cell short of the
    // other, as the bricks under a bevelled top do. (Counting only those
    // that ran the whole way, a wall of bevelled bricks had none, some
    // other way was taken, and the wall's own face was patterned over as
    // if it were a side.)
    let through = (0..3).max_by_key(|k| built.bricks.iter().filter(|b| b.min[*k] == lo[*k] && b.ext[*k] >= (hi[*k] - lo[*k] - 1).max(1)).count()).unwrap_or(2);
    if hi[through] - lo[through] < LEAST_SIDE + 2 {
        return;
    }
    let at = |cell: [i32; 3]| (0..3).all(|k| cell[k] >= lo[k] && cell[k] < hi[k]).then(|| (((cell[2] - lo[2]) as i64 * size[1] + (cell[1] - lo[1]) as i64) * size[0] + (cell[0] - lo[0]) as i64) as usize);
    let cells_of = |min: [i32; 3], ext: [i32; 3]| (0..ext[2]).flat_map(move |z| (0..ext[1]).flat_map(move |y| (0..ext[0]).map(move |x| [min[0] + x, min[1] + y, min[2] + z])));
    let mut filled = vec![false; size.iter().product::<i64>() as usize];
    for brick in &built.bricks {
        for cell in cells_of(brick.min, brick.ext) {
            filled[at(cell).unwrap()] = true;
        }
    }
    // the faces: which way each looks, the layer of cells it is, and its cells
    let mut claimed = vec![false; filled.len()];
    // which way each face looks (-1 or 1), and whether it is laid two cells deep, for sunk mortar
    let mut faces: Vec<(usize, i32, Vec<(i32, i32)>, i32, bool)> = Vec::new();
    let sink = mortar_sunk(mosaic);
    for side in (0..3).filter(|k| *k != through) {
        let (ua, va) = match side {
            0 => (1, 2),
            1 => (0, 2),
            _ => (0, 1),
        };
        for outwards in [-1, 1] {
            let mut layers: std::collections::BTreeMap<i32, Vec<[i32; 3]>> = std::collections::BTreeMap::new();
            for brick in built.bricks.iter().filter(|b| b.mask == CUBE) {
                let layer = if outwards < 0 { brick.min[side] } else { brick.min[side] + brick.ext[side] - 1 };
                let (mut min, mut ext) = (brick.min, brick.ext);
                (min[side], ext[side]) = (layer, 1);
                for cell in cells_of(min, ext).filter(|cell| cell[through] > lo[through] && cell[through] < hi[through] - 1) {
                    let mut beyond = cell;
                    beyond[side] += outwards;
                    if at(beyond).is_none_or(|k| !filled[k]) && !claimed[at(cell).unwrap()] {
                        layers.entry(layer).or_default().push(cell);
                    }
                }
            }
            for (layer, cells) in layers {
                let span = |k: usize| cells.iter().map(|cell| cell[k]).max().unwrap() - cells.iter().map(|cell| cell[k]).min().unwrap() + 1;
                // A side of the form, and not a step of a curve: it is the
                // form's outermost layer that way, and runs at least half
                // the form's length each way across it. The rim of a disc
                // is steps a few cells long, each flat and open to the
                // air, and a patch of pattern on every one made a curve
                // into a patchwork.
                let outermost = layer == if outwards < 0 { lo[side] } else { hi[side] - 1 };
                let broad = |k: usize| span(k) >= LEAST_SIDE && 2 * span(k) >= hi[k] - lo[k];
                if !outermost || !broad(ua) || !broad(va) {
                    continue;
                }
                for cell in &cells {
                    claimed[at(*cell).unwrap()] = true;
                }
                // Sunk mortar needs a second layer behind the face, for the
                // mortar to keep a cell of while the bricks keep two. Taken
                // only where the whole of it is there and no other face has
                // it (a corner), or the face is laid one cell deep and flat.
                let inner = |cell: &[i32; 3]| {
                    let mut behind = *cell;
                    behind[side] -= outwards;
                    behind
                };
                let deep = sink && cells.iter().all(|cell| at(inner(cell)).is_some_and(|k| filled[k] && !claimed[k]));
                if deep {
                    for cell in &cells {
                        claimed[at(inner(cell)).unwrap()] = true;
                    }
                }
                let mut flat: Vec<(i32, i32)> = cells.iter().map(|cell| (cell[ua], cell[va])).collect();
                flat.sort_by_key(|(u, v)| (*v, *u));
                faces.push((side, layer, flat, outwards, deep));
            }
        }
    }
    if faces.is_empty() {
        return;
    }
    // Every whole brick gives up its cells that are part of a face. Such a
    // cell is in one of the brick's six outer layers (it is open to the
    // air one way), so the brick is peeled a layer at a time, each layer
    // that holds any: the rest of that layer stays as loose cells, to be
    // joined up again, and what is left of the brick stays one brick.
    let (mut bricks, mut shades): (Vec<CellBrick>, Vec<u8>) = (Vec::with_capacity(built.bricks.len()), Vec::with_capacity(built.bricks.len()));
    let mut loose: Vec<(CellBrick, u8)> = Vec::new();
    for (brick, shade) in built.bricks.iter().zip(&built.shades) {
        let (mut min, mut ext) = (brick.min, brick.ext);
        // (again while it still holds any: a face laid two cells deep claims a second layer, which is a brick's outer layer only once the first is gone)
        let mut peeled = brick.mask == CUBE;
        while peeled {
            peeled = false;
            for k in 0..3 {
                for far in [false, true] {
                    if ext.contains(&0) {
                        continue;
                    }
                    let (mut from, mut span) = (min, ext);
                    (from[k], span[k]) = (if far { min[k] + ext[k] - 1 } else { min[k] }, 1);
                    if !cells_of(from, span).any(|cell| claimed[at(cell).unwrap()]) {
                        continue;
                    }
                    loose.extend(cells_of(from, span).filter(|cell| !claimed[at(*cell).unwrap()]).map(|cell| (CellBrick { special: Special::NONE, mask: CUBE, min: cell, ext: [1; 3] }, *shade)));
                    ext[k] -= 1;
                    if !far {
                        min[k] += 1;
                    }
                    peeled = true;
                }
            }
        }
        if !ext.contains(&0) {
            bricks.push(CellBrick { special: Special::NONE, mask: brick.mask, min, ext });
            shades.push(*shade);
        }
    }
    for (brick, shade) in crate::pattern::joined(loose, spec.max_ext.max(1)) {
        bricks.push(brick);
        shades.push(shade);
    }
    // (the threads are for the tiles drawn on each face, see `pattern::drawn`: finding the faces is done here, on one)
    let opts = fit_planar::Opts { brick_cost: 0.0, max_ext: spec.max_ext, wedges: spec.wedges, threads };
    for (side, layer, flat, outwards, deep) in &faces {
        if !deep {
            crate::pattern::lay_mosaic_on(flat, mosaic, *side, *layer, 1, &opts, &mut bricks, &mut shades);
            continue;
        }
        // Two cells deep, its top (where the mortar is sunk) the layer open
        // to the air. The laying cuts into the high side of what it lays,
        // so a face looking the low way is laid and then turned over along
        // its axis, about the middle of its two layers.
        let w0 = if *outwards > 0 { layer - 1 } else { *layer };
        let from = bricks.len();
        crate::pattern::lay_mosaic_on(flat, mosaic, *side, w0, 2, &opts, &mut bricks, &mut shades);
        if *outwards < 0 {
            for brick in &mut bricks[from..] {
                brick.min[*side] = 2 * w0 + 2 - (brick.min[*side] + brick.ext[*side]);
                brick.mask = crate::shapes::mirror_mask(brick.mask, *side);
            }
        }
    }
    (built.bricks, built.shades) = (bricks, shades);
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
        Solid::Lathe { .. } if !measured => [false, true].into_iter().find_map(|short_sides| turned(&coarse, &solid, g, short_sides, threads)),
        _ => None,
    };
    // (a glazed form is laid out by `glass`, which tells its frame from its panes: `None` for any other)
    let glazed = if grain == 1 && quick.is_none() { part(0.05, fitted, Stage::Fitting, || crate::glass::fit(&coarse, &solid, &path, threads)) } else { None };
    let is_glazed = glazed.is_some();
    let mut built = match (glazed, quick) {
        (Some(glazed), _) => glazed,
        (None, Some(bricks)) => Built { bricks, solid: 0.0, error: 0.0, path, grain: 1, unmeasured: true, shades: Vec::new() },
        (None, None) => part(0.05, fitted, Stage::Fitting, || fit(&coarse, &solid, path, g, threads)),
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
    for (k, twice) in mirrors(&coarse).into_iter().enumerate() {
        let Some(twice) = twice else { continue };
        for b in &mut built.bricks {
            b.min[k] = twice as i32 - b.min[k] - b.ext[k];
            // each corner of the box changes ends along this axis
            b.mask = crate::shapes::mirror_mask(b.mask, k);
            b.special = b.special.mirrored(k);
        }
        for p in &mut built.path {
            p[k] = twice - p[k];
        }
    }
    for b in &mut built.bricks {
        b.min = b.min.map(|v| v * grain);
        b.ext = b.ext.map(|v| v * grain);
    }
    for p in &mut built.path {
        *p *= g;
    }
    built.solid *= g * g * g;
    built.error *= g * g * g;
    built.grain = grain;
    Ok(built)
}

/// A form ready to fit: a flat outline pushed straight through the grid, or
/// a volume. Kept apart from the fitting so that the same form can be asked
/// afterwards where its surface is (see [`Probe`]).
pub enum Solid {
    /// `region` lies across `axis`, in the plane of the other two axes, and
    /// fills cells `w0..w0 + depth` along it.
    Flat {
        region: Region,
        axis: usize,
        min: [i32; 2],
        max: [i32; 2],
        w0: i32,
        depth: i32,
    },
    Volume {
        field: Field,
        min: [i32; 3],
        max: [i32; 3],
    },
    /// A sphere or ellipsoid, which has a fitter of its own (`fit_round`).
    /// `field` is the same solid as a distance function, for measuring the
    /// result and for the cell-by-cell fitter where that one does not apply.
    Round {
        round: Round,
        field: Field,
        min: [i32; 3],
        max: [i32; 3],
    },
    /// A round tube along a curve lying across `axis`, built as a stack of
    /// flat outlines: each of `layers` is an outline, the first cell it
    /// fills along the axis, and how many. `field` is the true round tube,
    /// which the result is measured against.
    Stack {
        layers: Vec<(Region, i32, i32)>,
        axis: usize,
        min: [i32; 2],
        max: [i32; 2],
        field: Field,
    },
    /// A profile spun about an upright axis, which has a fitter of its own
    /// (`fit_lathe`): `profile` is the solid's section in the half-plane of
    /// (distance from the axis, height), reaching `far` from the axis and
    /// from `low` to `high`. `field` is the same solid as a distance function.
    Lathe { profile: Region, axis: DVec2, far: f64, low: f64, high: f64, field: Field, min: [i32; 3], max: [i32; 3] },
    /// A pyramid, whose bricks follow from its size with no fitting (see
    /// `fit_pyramid`); `None` where it cannot be laid out that way. `field`
    /// is the same solid as a distance function.
    Pyramid { bricks: Option<Vec<CellBrick>>, field: Field, min: [i32; 3], max: [i32; 3] },
    /// A round tube along a curve lying across `axis`, built as a pipe: an
    /// octagon in section (see `fit_stack`). `top` is the band of its flat
    /// top and `full` the band of its whole width; it fills `layers` cells
    /// along the axis from `first`, the outer `chamfer` of them at each end
    /// sloping. `field` is the true round tube.
    Pipe {
        top: Region,
        full: Region,
        chamfer: i32,
        /// how many layers each chamfer takes
        rise: i32,
        axis: usize,
        first: i32,
        layers: i32,
        min: [i32; 2],
        max: [i32; 2],
        field: Field,
    },
    /// Furniture, which comes with its bricks and their colours and is
    /// its bricks exactly (see [`crate::furniture`]).
    Furniture(Box<crate::furniture::Model>),
    /// A maze, which is several outlines and colours at once and is built
    /// by its own code (see [`crate::maze::walls`]).
    Maze(Box<crate::maze::walls::Walls>),
    /// A mesh from a file, which is asked for its bricks by its own code
    /// (see [`crate::mesh::form`]).
    Mesh(Box<crate::mesh::Stood>),
    /// A patch of grass, which is laid out from the height of its ground
    /// and is its bricks exactly, as furniture is (see [`crate::grass`]).
    Grass(std::sync::Arc<crate::grass::Model>),
    /// A pillar, laid out part by part and measured afterwards against the
    /// union of its parts (see [`crate::pillar`]).
    Pillar(Box<crate::pillar::Model>),
}

/// The two axes a flat form's outline is drawn in, given the one it lies across.
pub fn plane_axes(axis: usize) -> (usize, usize) {
    [(1, 2), (0, 2), (0, 1)][axis.min(2)]
}

impl Solid {
    /// Negative inside the form, positive outside; near the surface, the
    /// distance to it in cells.
    pub fn distance(&self, p: DVec3) -> f64 {
        match self {
            Solid::Volume { field, .. }
            | Solid::Stack { field, .. }
            | Solid::Round { field, .. }
            | Solid::Pyramid { field, .. }
            | Solid::Lathe { field, .. }
            | Solid::Pipe { field, .. } => field.eval(p),
            Solid::Furniture(model) => model.distance(p),
            Solid::Maze(walls) => walls.distance(p),
            Solid::Mesh(stood) => stood.distance(p),
            Solid::Grass(lawn) => lawn.distance(p),
            Solid::Pillar(model) => model.distance(p),
            Solid::Flat {
                region,
                axis,
                w0,
                depth,
                ..
            } => {
                let (ua, va) = plane_axes(*axis);
                let w = p[*axis];
                region
                    .eval(DVec2::new(p[ua], p[va]))
                    .max(*w0 as f64 - w)
                    .max(w - (*w0 + *depth) as f64)
            }
        }
    }
}

/// The form a spec describes, to ask where it is: for checking a fit against
/// the form itself, independently of the fitter.
pub struct Probe {
    solid: Solid,
    /// an arch's plinths, imposts and columns, beside its outline (see `legs::parts`)
    legs: Option<legs::Parts>,
    grain: f64,
    /// see [`mirrors`]
    mirror: [Option<f64>; 3],
    /// see `Spec::turned`
    turn: Turn,
    /// the most cells the form may be measured over: its [`Spec::most_cells`] (see `report::measure`)
    pub(crate) most_cells: i64,
}

impl Probe {
    /// The form as it was fitted at brick size `grain` (a `Built`'s `grain`).
    pub fn new(spec: &Spec, grain: i32) -> Result<Probe, String> {
        let coarse = coarse(spec, grain);
        let (solid, path) = solid(&coarse, Threads::available())?;
        let legs = match (&coarse.form, &solid) {
            (Form::Arch(_), Solid::Flat { axis, .. }) => legs::stance(&coarse, &path, *axis).map(|stance| legs::parts(&stance)),
            _ => None,
        };
        Ok(Probe { solid, legs, grain: grain.max(1) as f64, mirror: mirrors(&coarse), turn: Turn::of(&spec.snapped()), most_cells: spec.most_cells })
    }

    /// Signed distance from the form's surface at `p`, in cells: negative inside.
    pub fn distance(&self, p: DVec3) -> f64 {
        // asked about the form as it faces; answered about the form as fitted
        let p = if self.turn.is_none() { p } else { self.turn.back(p) };
        let mut q = p / self.grain;
        for (k, twice) in self.mirror.into_iter().enumerate() {
            if let Some(twice) = twice {
                q[k] = twice - q[k];
            }
        }
        let legs = self.legs.as_ref().map_or(f64::INFINITY, |legs| legs.distance(q));
        self.solid.distance(q).min(legs) * self.grain
    }

    /// For a flat form, the axis it lies across and the first cell and depth
    /// it fills along that axis.
    pub fn flat(&self) -> Option<(usize, i32, i32)> {
        match &self.solid {
            Solid::Flat {
                axis, w0, depth, ..
            } => {
                // mirrored along its own axis, the form fills the cells opposite
                let first = self.mirror[*axis].map_or(*w0, |twice| twice as i32 - *w0 - *depth);
                Some((*axis, first * self.grain as i32, *depth * self.grain as i32))
            }
            Solid::Volume { .. }
            | Solid::Stack { .. }
            | Solid::Round { .. }
            | Solid::Pyramid { .. }
            | Solid::Lathe { .. }
            | Solid::Furniture(_)
            | Solid::Grass(_)
            | Solid::Maze(_)
            | Solid::Mesh(_)
            | Solid::Pillar(_)
            | Solid::Pipe { .. } => None,
        }
    }

    /// A probe of a form at hand, for measuring bricks fitted to it at brick size 1.
    fn of(solid: Solid) -> Probe {
        Probe { solid, legs: None, grain: 1.0, mirror: [None; 3], turn: Turn { orientation: UPRIGHT, about: [0; 3] }, most_cells: USUAL_MOST_CELLS }
    }
}

/// The form of an already snapped spec, and its curve for drawing.
///
/// (A sphere or a pyramid with points added to it was once warped here
/// and refitted cell by cell where the points reached, `Field::Warp` and
/// `patched`. Added points were removed from every form but a lawn's
/// ground, which is built by the plant code: they gave bad results on the
/// sphere and the rest.)
/// A form's solid alone, on one thread: for what needs only its outline,
/// such as how large a stained window's face is (`glass::settle`), without
/// building it.
pub(crate) fn solid_of(spec: &Spec) -> Result<Solid, BuildError> {
    solid(spec, Threads::ONE).map(|(solid, _)| solid)
}

/// An arched window's opening on columns, for its glazing to fill (see
/// `legs::Stance::opening`): the inner faces of its columns, and the ground
/// its sill stands on. `None` for any other form. `spec` is the form as
/// the lattice has it, as `glass::fit` is given it.
pub(crate) fn window_opening(spec: &Spec) -> Option<(f64, f64, f64)> {
    let (solid, path) = solid(spec, Threads::ONE).ok()?;
    let Solid::Flat { axis, .. } = solid else { return None };
    let opening = legs::stance(spec, &path, axis)?.opening(spec.fill)?;
    Some((opening.left, opening.right, opening.bottom))
}

fn solid(spec: &Spec, threads: Threads) -> Result<(Solid, Vec<DVec3>), BuildError> {
    // (how many points a form needs is one of its facts; each arm asks for them before anything else it does)
    let needs = spec.form.facts().points;
    let need = || if spec.points.len() < needs { Err(BuildError::NeedsPoints { needs, has: spec.points.len() }) } else { Ok(&spec.points[..]) };
    match spec.form {
        Form::Arc => {
            let p = need()?;
            let c = circle3(p[0], p[1], p[2]).ok_or("the three points are in a straight line")?;
            let path = c.path(0.0, if spec.closed { 2.0 * PI } else { c.a2 });
            curve(spec, path, spec.closed, Some(c.normal))
        }
        Form::Circle => {
            let centre = need()?[0];
            let c = Circle::axis_aligned(centre, spec.radius, spec.plane.min(2));
            // stretched within its own plane, a circle is an ellipse; its
            // stretch across the plane is the depth of a round tube (see `stacked`)
            let mut within = spec.stretch.max(DVec3::splat(0.05));
            within[spec.plane.min(2)] = 1.0;
            let path = c.path(0.0, 2.0 * PI).into_iter().map(|p| centre + (p - centre) * within).collect();
            curve(spec, path, true, Some(c.normal))
        }
        Form::Arch(kind) => {
            let p = need()?;
            // (A Conic's feet are its first and third points, and its control
            // the second, with its weight. Given its feet alone, it is the
            // parabola of its rise, as the Parabolic type was: see `arch`.)
            let (feet, control) = match kind {
                ArchType::Conic if p.len() >= 3 => ((p[0], p[2]), Some(Control { at: p[1], weight: spec.weights.get(1).copied().unwrap_or(1.0) })),
                _ => ((p[0], p[1]), None),
            };
            let rise = spec
                .rise
                .unwrap_or_else(|| kind.default_rise(feet.0.distance(feet.1) / 2.0));
            let (path, normal) = arch(feet.0, feet.1, kind, rise, DVec3::Z, control)?;
            curve(spec, path, false, Some(normal))
        }
        Form::Spline => curve(spec, catmull_rom(need()?, spec.closed)?, spec.closed, None),
        Form::Bezier => curve(spec, rational_bezier(need()?, &spec.weights)?, false, None),
        Form::Sphere => {
            let center = need()?[0];
            let radii = spec.stretch.max(DVec3::splat(0.05)) * spec.radius;
            let (lo, hi) = spec
                .cut
                .map_or((f64::NEG_INFINITY, f64::INFINITY), |(lo, hi)| {
                    (center.z + lo, center.z + hi)
                });
            let field = Field::Ellipsoid {
                center,
                radii,
                shell: (!spec.fill).then_some(spec.thick),
                lo,
                hi,
            };
            let (mut min, mut max) = (center - radii, center + radii);
            min.z = min.z.max(lo);
            max.z = max.z.min(hi);
            let (solid, path) = volume(field.clone(), min, max, Vec::new(), spec.most_cells)?;
            let Solid::Volume { min, max, .. } = solid else {
                unreachable!()
            };
            let round = Round {
                center,
                radii,
                shell: (!spec.fill).then_some(spec.thick),
                lo,
                hi,
                max_ext: spec.max_ext,
            };
            Ok((
                Solid::Round {
                    round,
                    field,
                    min,
                    max,
                },
                path,
            ))
        }
        Form::Pyramid => {
            let base = need()?[0];
            let half = [spec.radius * spec.stretch.x.max(0.05), spec.radius * spec.stretch.y.max(0.05)];
            // not filled, it is hollow: a tent with walls `thick` through, measured straight up
            let pyramid = Pyramid { base, half, height: spec.rise.unwrap_or(spec.radius), max_ext: spec.max_ext, shell: (!spec.fill).then_some(spec.thick) };
            // measured against the pyramid as the lattice has it; off the
            // half-cell grid it has no such place and is fitted as it stands
            let (field, lo, hi) = match pyramid.snapped() {
                Some(at) => {
                    let floor = DVec3::new(base.x, base.y, at.floor as f64);
                    (Field::Pyramid { base: floor, half: at.half, top: at.top, height: at.height as f64 }, floor - DVec3::new(at.half[0], at.half[1], 0.0), floor + DVec3::new(at.half[0], at.half[1], at.height as f64))
                }
                None => (Field::Pyramid { base, half, top: [0.0; 2], height: pyramid.height.max(1.0) }, base - DVec3::new(half[0], half[1], 0.0), base + DVec3::new(half[0], half[1], pyramid.height.max(1.0))),
            };
            // less the pyramid of air inside it, where it is hollow and big enough to be
            let field = match pyramid.hollow() {
                Some(air) => {
                    // standing on the same floor, so the hollow is open underneath
                    let floor = DVec3::new(base.x, base.y, air.floor as f64);
                    Field::Without(Box::new(field), Box::new(Field::Pyramid { base: floor, half: air.half, top: air.top, height: air.height as f64 }))
                }
                None => field,
            };
            let (solid, path) = volume(field.clone(), lo, hi, Vec::new(), spec.most_cells)?;
            let Solid::Volume { min, max, .. } = solid else { unreachable!() };
            Ok((Solid::Pyramid { bricks: fit_pyramid(&pyramid), field, min, max }, path))
        }
        Form::Cube => cube::cube(spec, need()?[0]),
        // (its box is a cube's, so that its dots and sizes are a cube's too; it has no curve to draw)
        Form::Furniture => Ok((Solid::Furniture(Box::new(crate::furniture::Model::new(&spec.furniture, cube::sides(spec, need()?[0]), spec.max_ext, spec.wedges)?)), Vec::new())),
        Form::Maze => {
            // (a rug is not wrapped along walls, and a hedge takes no pattern: see `maze::walls`)
            let walls = crate::maze::walls::Walls::new(&spec.maze, need()?[0], spec.radius, spec.thick, spec.rise, &spec.tree, spec.mosaic.is_some())?;
            let (lo, hi) = walls.bounds();
            check_size(&[(hi.x - lo.x) as i64, (hi.y - lo.y) as i64, (hi.z - lo.z) as i64], spec.most_cells)?;
            Ok((Solid::Maze(Box::new(walls)), Vec::new()))
        }
        Form::Pillar => {
            let foot = need()?[0];
            let lay = crate::pillar::Lay { max_ext: spec.max_ext, wedges: spec.wedges, threads, most_cells: spec.most_cells };
            Ok((Solid::Pillar(Box::new(crate::pillar::Model::new(&spec.pillar, foot, spec.radius, spec.rise, lay)?)), Vec::new()))
        }
        // (nothing is fitted to placed bricks, and they join nothing: see `try_build`)
        Form::Bricks => Err("placed bricks are not a solid to fit".into()),
        Form::Imported => Ok((Solid::Mesh(Box::new(crate::mesh::Stood::new(&spec.import, need()?[0], spec.radius, (!spec.fill).then_some(spec.thick), spec.most_cells)?)), Vec::new())),
        Form::Tree => {
            let foot = need()?[0];
            let (usual, _) = crate::tree::Tree::usual_size(spec.tree.kind);
            let (height, spread) = (spec.rise.unwrap_or(usual), spec.radius);
            // A plant in a pot is laid out by the furniture's code, as it
            // was when it was furniture, in the box on its point's floor:
            // `rise` tall, `radius` to each side front to back and
            // `stretch.x` times that side to side.
            if let Some(piece) = spec.tree.pot.furniture(spec.tree.kind, spec.tree.seed, spec.tube) {
                let side = |middle: f64, half: f64| {
                    let long = (2.0 * half).round().max(1.0);
                    let low = (middle - long / 2.0 - 0.5).ceil();
                    (low, low + long)
                };
                let floor = foot.z.floor();
                let sides = [side(foot.x, spread * spec.stretch.x.max(0.05)), side(foot.y, spread), (floor, floor + height.round().max(1.0))];
                return Ok((Solid::Furniture(Box::new(crate::furniture::Model::new(&piece, sides, spec.max_ext, spec.wedges)?)), Vec::new()));
            }
            // Refused by its size before it is grown: a tree's parts are
            // as many as its size has room for. This is a guard against
            // a size no tree could be grown at, and is loose on purpose:
            // half the most a tree could reach each way. The room the
            // grown tree does take is checked when it is fitted. (At the
            // full reach each way, eight times the cells, an oak was
            // refused from about 150 tall, a size it builds at easily.)
            let (lay, path) = tree_lay(spec, foot)?;
            let reach = (spread + height / 2.0) as i64 + 8;
            let run = lay.run.iter().fold((DVec3::MAX, DVec3::MIN), |(lo, hi), p| (lo.min(*p), hi.max(*p)));
            // (a plant with no line takes no more room for one)
            let (long, wide) = if lay.run.is_empty() { (reach, reach) } else { ((run.1.x - run.0.x) as i64 / 2 + reach, (run.1.y - run.0.y) as i64 / 2 + reach) };
            check_size(&[long, wide, height as i64 + 8], spec.most_cells)?;
            let tree = std::sync::Arc::new(crate::tree::Model::laid(&spec.tree, foot, height, spread, &lay));
            let (lo, hi) = tree.bounds();
            volume(Field::Tree(tree), lo, hi, path, spec.most_cells)
        }
        // A lawn is laid out and not fitted (see `crate::grass`): it comes with its bricks, as furniture does.
        Form::Landscape => {
            let foot = need()?[0];
            let (height, spread) = (spec.rise.unwrap_or(crate::grass::USUAL_SIZE.0), spec.radius);
            let (lay, path) = tree_lay(spec, foot)?;
            lawn_room(&lay, height, spread, spec.most_cells)?;
            Ok((Solid::Grass(crate::grass::Model::new(&spec.grass, foot, height, spread, &lay, spec.max_ext, threads)), path))
        }
        Form::Revolve => {
            let p = need()?;
            let axis = p[0].truncate();
            let profile: Vec<DVec3> = p
                .iter()
                .map(|q| DVec3::new(q.truncate().distance(axis), q.z, 0.0))
                .collect();
            let path = catmull_rom(&profile, false)?;
            // (the spline through the profile's points can swing past the
            // axis between two points near it: held to the axis's own side)
            let path: Vec<DVec3> = path.into_iter().map(|q| DVec3::new(q.x.max(0.0), q.y, 0.0)).collect();
            let region = if spec.fill {
                // close the profile along the axis
                let mut poly: Vec<DVec2> = path.iter().map(|q| q.truncate()).collect();
                poly.push(DVec2::new(0.0, path[path.len() - 1].y));
                poly.push(DVec2::new(0.0, path[0].y));
                Region::Fill(Fill::new(poly))
            } else {
                Region::Stroke(Stroke::new(&path, spec.thick / 2.0, false, Some(0.0)))
            };
            let far = path.iter().fold(0.0, |m: f64, q| m.max(q.x)) + spec.thick / 2.0;
            let (z0, z1) = path
                .iter()
                .fold((f64::MAX, f64::MIN), |(a, b), q| (a.min(q.y), b.max(q.y)));
            let half = spec.thick / 2.0;
            let min = DVec3::new(axis.x - far, axis.y - far, z0 - half);
            let max = DVec3::new(axis.x + far, axis.y + far, z1 + half);
            // the curve drawn in the editor: the profile, back in space
            let shown = catmull_rom(p, false)?;
            let (solid, path) = volume(Field::Revolve { axis, region: region.clone() }, min, max, shown, spec.most_cells)?;
            let Solid::Volume { field, min, max } = solid else { unreachable!() };
            Ok((Solid::Lathe { profile: region, axis, far, low: z0 - half, high: z1 + half, field, min, max }, path))
        }
    }
}

/// Where a form is mirrored along `axis` (see `Spec::mirror`): the middle
/// of its points, to the nearest half cell, so that a mirror image of a
/// brick is on the lattice too.
fn mirror_plane(spec: &Spec, axis: usize) -> Option<f64> {
    let lo = spec.points.iter().map(|p| p[axis]).fold(f64::INFINITY, f64::min);
    let hi = spec.points.iter().map(|p| p[axis]).fold(f64::NEG_INFINITY, f64::max);
    lo.is_finite().then(|| snap((lo + hi) / 2.0))
}

/// A curve made its own mirror image along `axis` about the plane at
/// `plane`: the part of it on the low side is kept, and followed by its
/// mirror image back the other way.
///
/// This is done to the curve and not to the bricks afterwards, as
/// [`symmetrise`] does for a form that is already symmetric: a brick that
/// lies across the middle of a lopsided form has no mirror image that
/// fits, and the two halves of the form would not meet. Mirrored first, the
/// form is fitted as any symmetric form is.
///
/// A curve that crosses the plane more than once (twice, if it is closed)
/// has no one low side to keep, and is returned as it is.
pub fn mirrored(path: &[DVec3], closed: bool, axis: usize, plane: f64) -> Vec<DVec3> {
    let n = path.len();
    if n < 2 {
        return path.to_vec();
    }
    let low = |p: DVec3| p[axis] <= plane + 1e-9;
    let image = |p: DVec3| {
        let mut q = p;
        q[axis] = 2.0 * plane - p[axis];
        q
    };
    // where the piece from `a` to `b` meets the plane
    let meets = |a: DVec3, b: DVec3| {
        let mut at = a + (b - a) * ((plane - a[axis]) / (b[axis] - a[axis]));
        at[axis] = plane;
        at
    };
    let pieces = if closed { n } else { n - 1 };
    // the pieces that go from one side to the other
    let crossings: Vec<usize> = (0..pieces).filter(|&i| low(path[i]) != low(path[(i + 1) % n])).collect();
    // the low side, from where it comes in to where it goes out
    let kept: Vec<DVec3> = match (closed, crossings.as_slice()) {
        (false, &[i]) if low(path[0]) => path[..=i].iter().copied().chain([meets(path[i], path[i + 1])]).collect(),
        // it ends on the low side: kept from the plane to its end, then turned round to start there
        (false, &[i]) => {
            let mut kept: Vec<DVec3> = [meets(path[i], path[i + 1])].into_iter().chain(path[i + 1..].iter().copied()).collect();
            kept.reverse();
            kept
        }
        (true, &[i, j]) => {
            // comes in over one crossing and goes out over the other
            let (into, out) = if low(path[(i + 1) % n]) { (i, j) } else { (j, i) };
            let mut kept = vec![meets(path[into], path[(into + 1) % n])];
            let mut at = (into + 1) % n;
            loop {
                kept.push(path[at]);
                if at == out {
                    break;
                }
                at = (at + 1) % n;
            }
            kept.push(meets(path[out], path[(out + 1) % n]));
            // from the plane, round the low side, back to the plane; the
            // image then comes back, less the two points on the plane
            let back: Vec<DVec3> = kept[1..kept.len() - 1].iter().rev().map(|p| image(*p)).collect();
            kept.extend(back);
            return kept;
        }
        _ => return path.to_vec(),
    };
    // out along the low side to the plane, and its image back from there
    let back: Vec<DVec3> = kept[..kept.len() - 1].iter().rev().map(|p| image(*p)).collect();
    kept.into_iter().chain(back).collect()
}

/// A curve as a flat band, a filled outline or a tube.
fn curve(
    spec: &Spec,
    path: Vec<DVec3>,
    closed: bool,
    normal: Option<DVec3>,
) -> Result<(Solid, Vec<DVec3>), BuildError> {
    if path.len() < 2 {
        return Err("the curve has no length".into());
    }
    // Made its own mirror image, along each axis asked for. A curve that
    // lies flat stays flat: `mirrored` changes only the coordinate along the
    // mirror's axis, and a curve lying flat across that same axis never
    // crosses the mirror, and is returned as it is.
    //
    // (A curve pulled out of its plane by an added point was once raised
    // here into columns between two sloped surfaces, `raised` and
    // `lifted_tube`. Added points were removed from every form but a
    // lawn's ground, because they gave bad results on the sphere and the
    // rest, and a curve that does not lie in one plane has never come this
    // way without them: it is fitted cell by cell as a tube or a band,
    // below.)
    let mut path = path;
    for axis in (0..3).filter(|a| spec.mirror[*a]) {
        if let Some(plane) = mirror_plane(spec, axis) {
            path = mirrored(&path, closed, axis, plane);
        }
    }
    if spec.hedged() {
        return hedge_over(spec, path, closed, normal);
    }
    // (a tube arch on legs: its tube run on down to the ground, see `legs::tube_legs`)
    if matches!(spec.form, Form::Arch(_)) && !closed {
        legs::tube_legs(spec, &mut path);
    }
    // the axis the curve lies flat across, if any: every point shares that coordinate
    let flat = (0..3).rev().find(|&a| {
        path.iter().all(|p| (p[a] - path[0][a]).abs() < 1e-6)
            && normal.is_none_or(|n| n[a].abs() > 1.0 - 1e-9)
    });
    let half = spec.thick / 2.0;
    if let Some(axis) = flat {
        return if spec.tube {
            stacked(spec, path, closed, axis)
        } else {
            planar(spec, path, closed, axis)
        };
    }
    if spec.fill {
        return Err(
            "only a curve lying flat along the grid can be filled; this one is tilted".into(),
        );
    }
    let reach = if spec.tube {
        half
    } else {
        half.max(spec.depth as f64 / 2.0)
    };
    let lo = path.iter().fold(DVec3::MAX, |a, p| a.min(*p)) - reach;
    let hi = path.iter().fold(DVec3::MIN, |a, p| a.max(*p)) + reach;
    let mut field = match normal {
        Some(normal) if !spec.tube => Field::Band {
            stroke: Stroke::new(&path, half, closed, Some(0.5)),
            origin: path[0],
            normal,
            half_depth: spec.depth as f64 / 2.0,
        },
        // a curve that does not lie in one plane has no flat band; a tube needs no plane
        _ => Field::Tube(Stroke::new(&path, half, closed, Some(0.5))),
    };
    // An arch askew to the grid stands on plain piers alone: each a box
    // the band's width and depth, turned to the arch, pushed up from the
    // ground to its foot (architecture.md §2.3, step 3). It is fitted cell
    // by cell, so a plinth, an impost or a column would be steps; and it
    // takes no pattern now, so the piers change nothing there.
    let mut lo = lo;
    if let (Some(legs), Some(normal), false, false) = (legs::asked(spec), normal, closed, spec.tube) {
        let ground = legs.ground.round();
        let along = (path[path.len() - 1] - path[0]).truncate().normalize_or_zero();
        let across = normal.truncate().normalize_or_zero();
        for foot in [path[0], path[path.len() - 1]].into_iter().filter(|f| f.z - 0.5 >= ground + 1.0 && along != DVec2::ZERO) {
            let at = foot.truncate();
            let (a, b) = (along * half, across * spec.depth as f64 / 2.0);
            let fill = Fill::new(vec![at - a - b, at + a - b, at + a + b, at - a + b]);
            field = Field::Either(Box::new(field), Box::new(Field::Plate { fill, axis: 2, lo: ground, hi: foot.z }));
            lo.z = lo.z.min(ground);
        }
    }
    volume(field, lo, hi, path, spec.most_cells)
}

/// How thick and how deep a form built as hedge is: what it was asked to
/// be, and no less either way than a hedge can be (see
/// [`crate::maze::LEAST_HEDGE`]). A maze's hedges are thickened the same
/// way.
pub fn hedge_size(spec: &Spec) -> (f64, f64) {
    (spec.thick.max(crate::maze::LEAST_HEDGE), (spec.depth as f64).max(crate::maze::LEAST_HEDGE))
}

/// A curve's band or tube built as clipped hedge: the solid the plain form
/// would be, with hedge grown over it (see [`crate::tree::over`]).
///
/// The solid is the band the cell-by-cell fitter is given for a curve
/// that lies askew, whichever way this one lies, because the hedge needs a
/// distance and not an outline. The opening of an arch is therefore the
/// plain arch's: the hedge is cut off a cell outside the band at the most.
/// Filling the opening (`fill`) is not done: a filled arch of hedge is a
/// wall, which the Plant form's hedge is.
///
/// More hedge than may be built is refused in the words a maze's is, and
/// [`build_upright`] then builds it at a larger brick size.
fn hedge_over(spec: &Spec, path: Vec<DVec3>, closed: bool, normal: Option<DVec3>) -> Result<(Solid, Vec<DVec3>), BuildError> {
    let (thick, deep) = hedge_size(spec);
    // (on legs, the band run on down from each foot to the ground, and the hedge grown over it all: a plain pier of hedge; a plinth or a column is not offered with hedge, architecture.md §2.3)
    let mut path = path;
    if let (Some(legs), false) = (legs::asked(spec), closed) {
        let ground = legs.ground.round() + 0.5;
        let n = path.len() - 1;
        if path[n].z - 0.5 >= ground + 0.5 {
            path.push(DVec3::new(path[n].x, path[n].y, ground));
        }
        if path[0].z - 0.5 >= ground + 0.5 {
            path.insert(0, DVec3::new(path[0].x, path[0].y, ground));
        }
    }
    let half = thick / 2.0;
    let long: f64 = path.windows(2).map(|pair| pair[0].distance(pair[1])).sum();
    let most = crate::maze::walls::MOST_HEDGE;
    if long * thick * deep > most {
        return Err(BuildError::TooMuchHedge { maze: false, long, thick, deep, most });
    }
    let (field, reach, least) = match normal {
        Some(normal) if !spec.tube => (Field::Band { stroke: Stroke::new(&path, half, closed, Some(0.5)), origin: path[0], normal, half_depth: deep / 2.0 }, half.max(deep / 2.0), half.min(deep / 2.0)),
        // (a curve that has left its plane has no flat band, as in `curve`)
        _ => (Field::Tube(Stroke::new(&path, half, closed, Some(0.5))), half, half),
    };
    let lo = path.iter().fold(DVec3::MAX, |a, p| a.min(*p)) - reach;
    let hi = path.iter().fold(DVec3::MIN, |a, p| a.max(*p)) + reach;
    // it stands on the floor of its lowest point, as a plant stands on the floor of its foot
    let low = path.iter().map(|p| p.z).fold(f64::MAX, f64::min);
    let foot = DVec3::new(0.0, 0.0, low);
    let stand = DVec3::new(0.0, 0.0, low.floor());
    let over = crate::tree::Over { solid: std::sync::Arc::new(move |p: DVec3| field.eval(p + stand)), lo: lo - stand, hi: hi - stand, half: least };
    let hedge = std::sync::Arc::new(crate::tree::Model::over(&spec.tree, foot, &over));
    let (grown_lo, grown_hi) = hedge.bounds();
    volume(Field::Tree(hedge), grown_lo, grown_hi, path, spec.most_cells)
}

/// Whether a flat band along `path` has to be moved half a cell to land on
/// the lattice (see `planar`). A filled outline is never moved.
fn band_off(spec: &Spec, path: &[DVec3], closed: bool, axis: usize) -> bool {
    !spec.fill && off_lattice(path, closed, plane_axes(axis).0, (spec.thick.round() as i32).max(1))
}

/// Where a band along `path` is laid in its plane, and how far it then runs
/// on past each end of an open path (see `planar`, which explains both).
/// Returns the path with its two coordinates in the plane moved, and the
/// one across the plane as it was.
///
/// A band that is `off` the lattice is moved half a cell towards the origin
/// along both axes of the plane. An arch is moved apart instead along the
/// line through its feet, each foot half a cell outward and the curve
/// between stretched to match, and towards the origin only along the other
/// axis. Moved all one way, an arch with its feet at cell centres, an odd
/// number of cells apart, had its middle moved off the lattice line it was
/// on and onto the middle of a column of cells. Ramps rising from both sides
/// cannot meet in one cell, so that column was built as one tall cube: a
/// hole at the crown, a brick hanging below the arch, and the arch one cell
/// further out on one side than the other (seen in a picture, 2026-11-17).
/// Moved apart, both feet still land on the lattice, since each moves half a
/// cell, and the arch keeps its own middle.
fn lay_band(spec: &Spec, path: &[DVec3], closed: bool, off: bool, axis: usize) -> (Vec<DVec3>, f64) {
    if !off {
        return (path.to_vec(), 0.5);
    }
    let (ua, va) = plane_axes(axis);
    let mut moved: Vec<DVec3> = path.to_vec();
    for p in &mut moved {
        (p[ua], p[va]) = (p[ua] - 0.5, p[va] - 0.5);
    }
    // an arch with its feet level along one axis of the plane is moved apart along it
    if let (Form::Arch(_), false, Some(first), Some(last)) = (spec.form, closed, path.first(), path.last()) {
        let along = [(ua, va), (va, ua)].into_iter().find(|&(k, other)| (last[other] - first[other]).abs() < 1e-6 && (last[k] - first[k]).abs() > 0.5);
        if let Some((k, _)) = along {
            let middle = (first[k] + last[k]) / 2.0;
            let half = (last[k] - first[k]).abs() / 2.0;
            let stretch = (half + 0.5) / half;
            for (m, p) in moved.iter_mut().zip(path) {
                m[k] = middle + (p[k] - middle) * stretch;
            }
        }
    }
    (moved, 0.0)
}

/// Whether a band `width` cells wide along `path` would have its edges half
/// way between lattice lines, where no brick can end.
///
/// Judged where the path sets out: an arch's foot. A closed path has no such
/// place, so it is judged at its furthest reach along the axis, which for a
/// ring is where its edge runs straight. Left half a cell off there, a
/// ring's outline fits that straight run as a row of unit triangles, each
/// half a cell, which is right by area and looks like the teeth of a saw.
fn off_lattice(path: &[DVec3], closed: bool, axis: usize, width: i32) -> bool {
    let at = if closed { path.iter().map(|p| p[axis]).fold(f64::NEG_INFINITY, f64::max) } else { path[0][axis] };
    let edge = at + width as f64 / 2.0;
    (edge - edge.round()).abs() > 0.25
}

fn planar(
    spec: &Spec,
    path: Vec<DVec3>,
    closed: bool,
    axis: usize,
) -> Result<(Solid, Vec<DVec3>), BuildError> {
    let (ua, va) = plane_axes(axis);
    let half = spec.thick / 2.0;
    // Points sit at cell centres, which centres a band an odd number of cells
    // wide: its ends are then run half a cell on, to the faces of the end
    // cells. A band an even number wide has to be centred on a lattice line
    // instead, or each side would cover half a row. Moving it half a cell
    // towards the origin does that, and puts its ends on lattice lines too
    // (an arch's feet land on the same floor either way), so it is not extended.
    //
    // That is the usual case, of points at cell centres. What decides is
    // whether the band's edge falls on a lattice line or half way between
    // two (see `off_lattice`): a ring of radius 38.5 about a cell's centre
    // runs along lattice lines, and it is then the odd widths that need the
    // half cell.
    //
    // An arch is moved apart rather than aside, to keep its own middle (see `lay_band`).
    let (moved, extend) = lay_band(spec, &path, closed, band_off(spec, &path, closed, axis), axis);
    let mut flat: Vec<DVec3> = moved.iter().map(|p| DVec3::new(p[ua], p[va], 0.0)).collect();
    // An arch on legs: its band run on down to each plain pier's foot, as
    // one stroke (see `legs`); or, on columns, cut level at the springing.
    let stance = if closed { None } else { legs::stance(spec, &path, axis) };
    let mut floor = f64::NEG_INFINITY;
    if let Some(stance) = &stance {
        if stance.column.is_none() {
            let n = flat.len() - 1;
            if stance.feet[1].standing {
                flat.push(stance.leg_end(flat[n].x, extend));
            }
            if stance.feet[0].standing {
                flat.insert(0, stance.leg_end(flat[0].x, extend));
            }
        } else {
            floor = stance.feet.iter().map(|f| f.spring).fold(f64::INFINITY, f64::min);
        }
    }
    // (what the outline's box must hold: the band, and a window's opening on columns)
    let mut flat_reach: Vec<DVec3> = Vec::new();
    let region = if spec.fill {
        let mut poly: Vec<DVec2> = flat.iter().map(|p| p.truncate()).collect();
        if closed {
            poly.pop(); // a closed path repeats its first point
        }
        if poly.len() < 3 {
            return Err("there is no area to fill".into());
        }
        // (a filled arch on legs fills down to their feet: the leg's end is a stroke's, run on by `extend`, and the fill reaches the ground itself)
        if let Some(stance) = &stance {
            let n = poly.len() - 1;
            for k in [0, n] {
                if (poly[k].y - stance.floor() - extend).abs() < 1e-9 {
                    poly[k].y -= extend;
                }
            }
            // A window on columns: the head over the opening between the
            // columns, down to the ground (see `legs::Stance::opening`).
            // The band stops at the springing, cut level as it is on
            // columns, and sits on the imposts, or the capitals.
            if let Some(opening) = stance.opening(true) {
                poly = opening.up.iter().copied().chain(poly).chain(opening.down.iter().copied()).collect();
                // (the box reaches down to the opening's foot, as it reaches a pier's)
                flat_reach.extend(opening.up.iter().chain(&opening.down).map(|p| p.extend(0.0)));
            }
        }
        // Glazed, a filled arch is a window: the band is its frame and the
        // fill its opening (see `glass::window`). Plain, it is the fill alone,
        // as it always was.
        if crate::glass::glazed(spec) && matches!(spec.form, Form::Arch(_)) {
            Region::Both(Stroke::new(&flat, half, false, Some(extend)), Fill::new(poly))
        } else {
            Region::Fill(Fill::new(poly))
        }
    } else {
        let band = Stroke::new(&flat, half, closed, Some(extend));
        match &stance {
            Some(stance) if floor.is_finite() || !stance.squares().is_empty() => Region::Legs { band, squares: stance.squares(), floor },
            _ => Region::Stroke(band),
        }
    };
    let pad = if spec.fill { 1.0 } else { half + 1.5 };
    let lo = flat.iter().chain(&flat_reach).fold(DVec3::MAX, |a, p| a.min(*p)) - pad;
    let hi = flat.iter().chain(&flat_reach).fold(DVec3::MIN, |a, p| a.max(*p)) + pad;
    let (min, max) = (
        [lo.x.floor() as i32, lo.y.floor() as i32],
        [hi.x.ceil() as i32, hi.y.ceil() as i32],
    );
    check_size(&[(max[0] - min[0]) as i64, (max[1] - min[1]) as i64], spec.most_cells)?;
    // pushed through the grid, centred on the cell the curve is in
    let w0 = path[0][axis].floor() as i32 - (spec.depth - 1) / 2;
    Ok((
        Solid::Flat {
            region,
            axis,
            min,
            max,
            w0,
            depth: spec.depth,
        },
        path,
    ))
}

/// How many cells across a round tube is built. For bands laid side by side,
/// the thickness to the nearest cell. For a pipe, whichever of the whole
/// numbers either side of the thickness gives the octagon nearer the circle
/// in area: a tube 6.5 across is far closer to an octagon 6 across (28 cells
/// against the circle's 33) than to one 7 across (41).
fn tube_count(spec: &Spec) -> i32 {
    let radius = spec.thick / 2.0;
    let round_area = PI * radius * radius;
    let octagon = |count: i32| ((count * count - 2 * chamfer_of(count).pow(2)) as f64 - round_area).abs();
    let (below, above) = ((spec.thick.floor() as i32).max(1), (spec.thick.ceil() as i32).max(1));
    let pipe = spec.wedges && !spec.protrude;
    if !pipe { (spec.thick.round() as i32).max(1) } else if octagon(below) <= octagon(above) { below } else { above }
}

/// The cells cut from each corner of a pipe `count` cells across, to make
/// its section an octagon.
fn chamfer_of(count: i32) -> i32 {
    ((count as f64 * (1.0 - std::f64::consts::FRAC_1_SQRT_2)).round() as i32).min((count - 1) / 2)
}

/// A round tube along a curve that lies flat across the grid, as a stack of
/// flat outlines.
///
/// Fitted as a volume, such a tube is hundreds of unit ramps and corner
/// pieces, since nothing in the volume fitter can follow a curve with a long
/// brick: a thin arc measured 265 bricks and 30% discrepancy, against 28
/// bricks as a flat band. But a tube lying flat is, in each layer of cells
/// across it, just a band of some width: widest through the middle, narrower
/// towards the two sides. Each layer is fitted as an outline, with long ramps
/// following the curve, and the layers are stacked. The tube's cross-section
/// comes out stepped, not chamfered; along its length, which is what the eye
/// follows, it is smooth.
fn stacked(
    spec: &Spec,
    path: Vec<DVec3>,
    closed: bool,
    axis: usize,
) -> Result<(Solid, Vec<DVec3>), BuildError> {
    let (ua, va) = plane_axes(axis);
    let radius = spec.thick / 2.0;
    // as for a flat band: centred on a lattice line if an even number of
    // cells across, on a row of cells if odd (see `planar`)
    // (how many cells across: see `tube_count`)
    let pipe = spec.wedges && !spec.protrude;
    let count = tube_count(spec);
    let (moved, extend) = lay_band(spec, &path, closed, off_lattice(&path, closed, ua, count), axis);
    let flat: Vec<DVec3> = moved.iter().map(|p| DVec3::new(p[ua], p[va], 0.0)).collect();
    // A circle may be stretched across its plane, which makes its tube that
    // many times as deep as it is wide: an oval in section.
    let deep = if spec.form == Form::Circle { spec.stretch[axis].max(0.05) } else { 1.0 };
    let depth = ((count as f64 * deep).round() as i32).max(1);
    let w0 = path[0][axis].floor() as i32 - (depth - 1) / 2;
    let centre = w0 as f64 + depth as f64 / 2.0;
    // a closed curve may be filled: each band then takes in all it encloses
    let outline: Vec<DVec2> = flat.iter().take(flat.len() - 1).map(|p| p.truncate()).collect();
    let filled = spec.fill && closed && outline.len() >= 3;
    let band = |half_width: f64| {
        let stroke = Stroke::new(&flat, half_width, closed, Some(extend));
        if filled { Region::Both(stroke, Fill::new(outline.clone())) } else { Region::Stroke(stroke) }
    };

    // each layer's half-width, from the circle, in whole cells less than the
    // radius so that every layer shares the tube's centre line
    let widths: Vec<f64> = (0..depth)
        .map(|i| {
            let off = (w0 as f64 + i as f64 + 0.5 - centre) / deep;
            let reach = (radius * radius - off * off).max(0.0).sqrt();
            (radius - (radius - reach).round()).max(0.5)
        })
        .collect();
    // neighbouring layers of one width are one deeper layer
    let mut layers: Vec<(Region, i32, i32)> = Vec::new();
    let mut at = 0;
    while at < widths.len() {
        let run = widths[at..]
            .iter()
            .take_while(|w| **w == widths[at])
            .count();
        layers.push((band(widths[at]), w0 + at as i32, run as i32));
        at += run;
    }

    let pad = radius + 1.5;
    let lo = flat.iter().fold(DVec3::MAX, |a, p| a.min(*p)) - pad;
    let hi = flat.iter().fold(DVec3::MIN, |a, p| a.max(*p)) + pad;
    let (min, max) = (
        [lo.x.floor() as i32, lo.y.floor() as i32],
        [hi.x.ceil() as i32, hi.y.ceil() as i32],
    );
    check_size(&[(max[0] - min[0]) as i64, (max[1] - min[1]) as i64, depth as i64], spec.most_cells)?;

    // the round tube itself, along the same shifted centre line
    let centre_line: Vec<DVec3> = flat
        .iter()
        .map(|p| {
            let mut q = DVec3::ZERO;
            (q[ua], q[va], q[axis]) = (p.x, p.y, centre);
            q
        })
        .collect();
    let mut field = Field::Tube(Stroke::new(&centre_line, radius, closed, Some(extend)));
    if deep != 1.0 {
        field = Field::Squash { inner: Box::new(field), axis, centre, factor: deep };
    }
    if filled {
        // filled, it is a plate with a rounded rim
        let plate = Field::Plate { fill: Fill::new(outline.clone()), axis, lo: w0 as f64, hi: (w0 + depth) as f64 };
        field = Field::Either(Box::new(field), Box::new(plate));
    }
    // As a pipe: a regular octagon, the roundest section bricks allow. Its
    // sloping sides are as long as its flat ones when each chamfer is
    // 1 - 1/sqrt(2) of the whole width. The flat top must be a band with an
    // inside, so the chamfer stops at least half a cell short of the middle;
    // a tube too thin for any chamfer is a square bar either way.
    // https://en.wikipedia.org/wiki/Octagon#Regular_octagon
    let half = count as f64 / 2.0;
    let chamfer = chamfer_of(count);
    // how many layers the chamfer takes: as many as it is wide, times the
    // stretch, and always leaving a wall between the two chamfers
    let rise = ((chamfer as f64 * deep).round() as i32).min((depth - 1) / 2);
    if pipe && chamfer > 0 && rise > 0 {
        let (top, full) = (band(half - chamfer as f64), band(half));
        return Ok((Solid::Pipe { top, full, chamfer, rise, axis, first: w0, layers: depth, min, max, field }, path));
    }
    Ok((
        Solid::Stack {
            layers,
            axis,
            min,
            max,
            field,
        },
        path,
    ))
}

fn volume(
    field: Field,
    lo: DVec3,
    hi: DVec3,
    path: Vec<DVec3>,
    most: i64,
) -> Result<(Solid, Vec<DVec3>), BuildError> {
    let min = (lo - 1.0).floor().to_array().map(|v| v as i32);
    let max = (hi + 1.0).ceil().to_array().map(|v| v as i32);
    check_size(&[0, 1, 2].map(|i| (max[i] - min[i]) as i64), most)?;
    Ok((Solid::Volume { field, min, max }, path))
}

/// A turned form laid out one of the two ways `fit_lathe` knows; `None` if
/// `solid` is not one or cannot be laid out so.
fn turned(spec: &Spec, solid: &Solid, g: f64, short_sides: bool, threads: Threads) -> Option<Vec<CellBrick>> {
    let Solid::Lathe { profile, axis, far, low, high, .. } = solid else { return None };
    let section = |out: f64, up: f64| profile.eval(DVec2::new(out, up));
    let lathe = Lathe { axis: *axis, section: &section, far: *far, low: *low, high: *high, brick_cost: spec.simplify / (g * g), short_sides, max_ext: spec.max_ext, threads };
    fit_lathe(&lathe).filter(|_| spec.wedges)
}

/// Fit bricks to a form that has been shrunk by `g` (see [`build_at`]).
///
/// The brick price applies to flat forms only (see `fit_volume::Opts` for
/// why a volume has none). It is given in fine cells and a flat form is
/// priced in its outline, by area, so on the coarse lattice it is divided by
/// `g` squared: deliberately not by the volume its depth gives each piece,
/// since depth only pushes the outline through the grid and making the form
/// deeper must not change how its outline is fitted.
fn fit(spec: &Spec, solid: &Solid, path: Vec<DVec3>, g: f64, threads: Threads) -> Built {
    match solid {
        // nothing to fit, and nothing to measure: the furniture is these bricks
        Solid::Furniture(model) => Built { bricks: model.bricks.clone(), solid: model.volume, error: model.error, path, grain: 1, unmeasured: false, shades: model.shades.clone() },
        // (a pillar is laid out part by part, each part measured as it is laid: see `pillar::Slab::lay`)
        Solid::Pillar(model) => Built { bricks: model.bricks.clone(), solid: model.solid, error: model.error, path, grain: 1, unmeasured: false, shades: model.shades.clone() },
        // (nor a lawn: it is these bricks)
        Solid::Grass(lawn) => Built { bricks: lawn.bricks.clone(), solid: lawn.volume, error: 0.0, path, grain: 1, unmeasured: false, shades: lawn.shades.clone() },
        Solid::Maze(walls) => {
            let (bricks, shades, solid, error) = walls.built(spec.mosaic.as_ref(), spec.wedges, spec.max_ext, spec.most_cells, threads);
            Built { bricks, solid, error, path, grain: 1, unmeasured: false, shades }
        }
        Solid::Mesh(stood) => {
            // (a brick's price is in cells of the finest lattice: `g` cubed of them to a cell of this one)
            let laid = stood.built(spec.wedges, spec.max_ext, spec.simplify / (g * g * g), threads);
            Built { bricks: laid.bricks, solid: laid.solid, error: laid.error, path, grain: 1, unmeasured: false, shades: laid.shades }
        }
        Solid::Volume { field, min, max } => {
            let opts = fit_volume::Opts {
                max_ext: spec.max_ext,
                wedges: spec.wedges,
                stretch: true,
                threads,
            };
            // (a tree's share of a progress bar, as timed: see `build_at`)
            let colours = matches!(field, Field::Tree(_));
            let fit = crate::progress::part(0.0, if colours { 0.88 } else { 1.0 }, crate::progress::Stage::Fitting, || fit_volume(&|p| field.eval(p), *min, *max, &opts));
            // a tree's bricks each have the colour of the part they are of
            let (bricks, shades) = match field {
                Field::Tree(tree) => crate::progress::part(0.88, 1.0, crate::progress::Stage::Colouring, || tree.colour(fit.bricks, spec.max_ext, spec.most_cells, threads)),
                _ => (fit.bricks, Vec::new()),
            };
            Built {
                bricks,
                solid: fit.solid,
                error: fit.error,
                path,
                grain: 1,
                unmeasured: false,
                shades,
            }
        }
        Solid::Lathe { field, min, max, .. } => {
            // Laid out both ways `fit_lathe` knows, and the closer kept: which
            // way suits depends on the form (a straight cone one, a thin
            // curved wall the other), and measuring both is cheaper than a
            // rule that would have to guess.
            let mut seen = crate::report::Seen::new();
            let form = Probe::of(Solid::Volume { field: field.clone(), min: *min, max: *max });
            let ways = [false, true].map(|short_sides| {
                // (half of a progress bar's share each: see `build_at`)
                let half = if short_sides { 0.5 } else { 0.0 };
                let bricks = crate::progress::part(half, half + 0.1, crate::progress::Stage::Fitting, || turned(spec, solid, g, short_sides, threads))?;
                let mut built = Built { bricks, solid: 0.0, error: 0.0, path: Vec::new(), grain: 1, unmeasured: true, shades: Vec::new() };
                // The two totals only: the record a report keeps of every
                // cell took most of the time here, and was thrown away. And
                // what the form holds of each cell is asked once for both.
                if let Ok((volume, wrong)) = crate::progress::part(half + 0.1, half + 0.5, crate::progress::Stage::Measuring, || crate::report::measure_with(&form, &built, &mut seen, threads)) {
                    (built.solid, built.error, built.unmeasured) = (volume, wrong, false);
                }
                Some(built)
            });
            let closer = ways.into_iter().flatten().min_by(|a, b| a.error.total_cmp(&b.error));
            match closer {
                Some(built) => Built { path, ..built },
                None => fit(spec, &Solid::Volume { field: field.clone(), min: *min, max: *max }, path, g, threads),
            }
        }
        Solid::Pyramid { bricks, field, min, max } => match bricks.clone().filter(|_| spec.wedges) {
            Some(bricks) => Built { bricks, solid: 0.0, error: 0.0, path, grain: 1, unmeasured: true, shades: Vec::new() },
            None => fit(spec, &Solid::Volume { field: field.clone(), min: *min, max: *max }, path, g, threads),
        },
        Solid::Round {
            round,
            field,
            min,
            max,
        } => match crate::progress::part(0.0, 0.1, crate::progress::Stage::Fitting, || fit_round_on(round, threads)).filter(|_| spec.wedges) {
            Some(bricks) => Built {
                bricks,
                solid: 0.0,
                error: 0.0,
                path,
                grain: 1,
                unmeasured: true,
                shades: Vec::new(),
            },
            // (the rest of the bar, if the sphere could not be laid out after all: see `build_at`)
            None => crate::progress::part(0.1, 1.0, crate::progress::Stage::Fitting, || fit(
                spec,
                &Solid::Volume {
                    field: field.clone(),
                    min: *min,
                    max: *max,
                },
                path,
                g,
                threads,
            )),
        },
        Solid::Flat {
            region,
            axis,
            min,
            max,
            w0,
            depth,
        } => {
            let mut bricks = Vec::new();
            let mut shades = Vec::new();
            let opts = fit_planar::Opts { brick_cost: spec.simplify / (g * g), max_ext: spec.max_ext, wedges: spec.wedges, threads };
            let fit = match (&spec.stones, &spec.mosaic) {
                // each stone its own outline, where a solid form is one
                (Some(stones), _) => crate::pattern::lay_stones(&|p| region.eval(p), stones, *axis, *min, *max, *w0, *depth, &opts, &mut bricks, &mut shades),
                // each colour of the mosaic its own outline
                (None, Some(mosaic)) => {
                    let fit = crate::pattern::lay_mosaic(&|p| region.eval(p), mosaic, *axis, *min, *max, *w0, *depth, &opts, &mut bricks, &mut shades);
                    sink_back_face(mosaic, *axis, *w0, *depth, 0, &mut bricks, &mut shades);
                    fit
                }
                (None, None) => fit_layer(spec, region, *axis, *min, *max, *w0, *depth, g, threads, &mut bricks),
            };
            let depth = *depth as f64;
            Built {
                bricks,
                solid: fit.solid * depth,
                error: fit.error * depth,
                path,
                grain: 1,
                unmeasured: false,
                shades,
            }
        }
        Solid::Pipe { top, full, chamfer, rise, axis, first, layers, min, max, .. } => {
            let opts = fit_planar::Opts { brick_cost: spec.simplify / (g * g), max_ext: spec.max_ext, wedges: true, threads };
            let narrower = |x: f64, y: f64| top.eval(DVec2::new(x, y));
            let fit = fit_planar_towards(&|x, y| full.eval(DVec2::new(x, y)), *min, *max, &opts, Some((&narrower, *chamfer)));
            let pipe = crate::fit_stack::Pipe { wall: &fit.pieces, top: &narrower, chamfer: *chamfer, rise: *rise, axis: *axis, first: *first, layers: *layers, max_ext: spec.max_ext };
            // measured against the round tube by the caller
            Built { bricks: crate::fit_stack::pipe(&pipe), solid: 0.0, error: 0.0, path, grain: 1, unmeasured: true, shades: Vec::new() }
        }
        Solid::Stack {
            layers,
            axis,
            min,
            max,
            ..
        } => {
            let mut bricks = Vec::new();
            for (region, w0, depth) in layers {
                fit_layer(spec, region, *axis, *min, *max, *w0, *depth, g, threads, &mut bricks);
            }
            // measured against the round tube by the caller
            Built {
                bricks,
                solid: 0.0,
                error: 0.0,
                path,
                grain: 1,
                unmeasured: true,
                shades: Vec::new(),
            }
        }
    }
}

/// Fit one flat outline and push it through cells `w0..w0 + depth` across `axis`.
#[allow(clippy::too_many_arguments)]
fn fit_layer(
    spec: &Spec,
    region: &Region,
    axis: usize,
    min: [i32; 2],
    max: [i32; 2],
    w0: i32,
    depth: i32,
    g: f64,
    threads: Threads,
    bricks: &mut Vec<CellBrick>,
) -> fit_planar::Fit {
    let (ua, va) = plane_axes(axis);
    let opts = fit_planar::Opts {
        brick_cost: spec.simplify / (g * g),
        max_ext: spec.max_ext,
        wedges: spec.wedges,
        threads,
    };
    let fit = fit_planar(&|x, y| region.eval(DVec2::new(x, y)), min, max, &opts);
    for piece in &fit.pieces {
        let mask = (0..8u8).fold(0u8, |m, c| {
            m | (piece.mask >> ((c >> ua & 1) | (c >> va & 1) << 1) & 1) << c
        });
        let mut at = 0;
        while at < depth {
            let run = (depth - at).min(spec.max_ext);
            let (mut min, mut ext) = ([0; 3], [0; 3]);
            (min[ua], min[va], min[axis]) = (piece.x, piece.y, w0 + at);
            (ext[ua], ext[va], ext[axis]) = (piece.w, piece.h, run);
            bricks.push(CellBrick { special: Special::NONE, mask, min, ext });
            at += run;
        }
    }
    fit
}

/// Where a hedge, a stand of reeds or a patch of grass lies (see
/// [`crate::tree::Lay`]), from its foot, and the same line in space for
/// drawing and for points to take hold of.
///
/// With two points or more the line is the smooth curve through them, as
/// a spline's is, closed if the form is. Grass's added points are the
/// touches of a brush on its ground (see [`crate::tree::Sculpt`]) and
/// leave its line alone: each is where it touched, and in place of how far
/// it was pulled, its range, whether it flattens (anything but 0), and its
/// amount. (A hedge or reeds were once bent further by points added to
/// their line. Added points were removed from every form but a lawn's
/// ground, because they gave bad results everywhere else.)
///
/// With one point it is straight along x, `stretch.x` times its radius
/// (half its thickness) each way: what a hedge was before it had a line, and what
/// MCP still asks for by giving a hedge or reeds one point. A length tied
/// to the thickness lengthens a hedge as it is widened: a hedge 240 long
/// made 160 thick was 1,600 long and three quarters of a million bricks,
/// each change of the slider back took seconds, and past a point the build
/// was refused and the giant stood. So a line has a length of its own,
/// which the thickness does not touch.
pub(crate) fn tree_lay(spec: &Spec, foot: DVec3) -> Result<(crate::tree::Lay, Vec<DVec3>), BuildError> {
    use crate::tree::{Kind, Lay, Tree};
    let level = |p: DVec3| DVec3::new(p.x, p.y, foot.z);
    let grass = spec.form == Form::Landscape;
    if !grass && !Tree::lies_along(spec.tree.kind) {
        // (a cherry's `closed`, which a tree has no other use for, is whether its fallen petals lie under it)
        return Ok((Lay { closed: spec.tree.kind == Kind::Cherry && spec.closed, ..Lay::default() }, Vec::new()));
    }
    let path: Vec<DVec3> = if spec.points.len() < 2 {
        let long = spec.radius * spec.stretch.x.clamp(1.0, MAX_SPAN);
        vec![foot - DVec3::X * long, foot + DVec3::X * long]
    } else {
        let through: Vec<DVec3> = spec.points.iter().map(|p| level(*p)).collect();
        let closed = spec.closed && through.len() > 2;
        // (`protrude`, which a plant has no other use for: straight from point to point, with a corner at each)
        if spec.protrude { through } else { catmull_rom(&through, closed)? }
    };
    let closed = spec.closed && spec.points.len() > 2;
    // (a lawn's ground and water are its own settings'; a hedge or reeds have none)
    let lay = if grass {
        let lawn = spec.grass.clamped();
        // (the smooth curve the dots pull towards, which Curviness rounds a landscape's outline to, see `rounded`; its straight outline is `path`)
        let curve: Vec<DVec3> = if spec.protrude && spec.closed && spec.points.len() > 2 && lawn.curvy > 0 { rounded(&spec.points.iter().map(|p| level(*p) - foot).collect::<Vec<_>>()) } else { Vec::new() };
        Lay { run: path.iter().map(|p| *p - foot).collect(), closed, sharp: spec.protrude && spec.points.len() >= 2, water: (lawn.water > 0).then(|| -(lawn.water as f64)), reeds: lawn.reeds as f64 / 10.0, levels: if lawn.raised { 2 } else { 1 }, cliffs: lawn.cliffs as u8, edge: lawn.edge.then(|| lawn.slope as f64 / 100.0), mounds: grass_touches(spec, foot), rough: lawn.rough as f64 / 100.0, stream: crate::grass::stream_wide(&lawn), island: lawn.island.then(|| lawn.protrude as f64 / 100.0), curve, curvy: if spec.protrude { (lawn.curvy as f64 / 30.0).min(1.0) } else { 0.0 }, wobble: ((lawn.curvy as f64 - 30.0) / 70.0).max(0.0) * crate::grass::WOBBLE, depth: Some(lawn.depth as f64) }
    } else {
        Lay { run: path.iter().map(|p| *p - foot).collect(), closed, sharp: spec.protrude && spec.points.len() >= 2, ..Lay::default() }
    };
    Ok((lay, path))
}

/// What a touch of a brush on grass has in the middle number of its
/// added point: this if it flattens, [`SHARP`] more if its edge is sharp
/// (see [`crate::tree::Sculpt`]). A touch saved before there were sharp
/// edges has this or 0, and is what it was.
pub const FLATTENS: f64 = 16.0;
/// See [`FLATTENS`].
pub const SHARP: f64 = 32.0;

/// The touches on a patch of grass's ground, as its added points have them.
fn grass_touches(spec: &Spec, foot: DVec3) -> Vec<crate::tree::Sculpt> {
    // (anything from 32 up is sharp, and of what is left anything but 0 flattens, as anything but 0 always did)
    spec.pulls.iter().map(|(at, by)| crate::tree::Sculpt { at: *at - foot, range: if by.x > 0.0 { by.x } else { spec.pull_reach }, flatten: by.y % SHARP != 0.0, sharp: by.y >= SHARP, amount: by.z }).collect()
}

/// The plant a spec describes, as the solid its bricks were fitted to:
/// for whoever needs to know which part of it a brick is (see
/// `tree::Model::shade`). `None` for a spec that is no plant, or one
/// built at a brick size other than 1, whose bricks are not where this
/// solid is.
pub fn plant(spec: &Spec) -> Option<std::sync::Arc<crate::tree::Model>> {
    let spec = spec.snapped();
    // (nor a plant in a pot, which is laid out as furniture is: see `solid_as_made`)
    if spec.form != Form::Tree || spec.grain > 1 || spec.tree.kind.plant().category == crate::tree::Category::Potted {
        return None;
    }
    let foot = *spec.points.first()?;
    let (lay, _) = tree_lay(&spec, foot).ok()?;
    let height = spec.rise.unwrap_or(crate::tree::Tree::usual_size(spec.tree.kind).0);
    Some(std::sync::Arc::new(crate::tree::Model::laid(&spec.tree, foot, height, spec.radius, &lay)))
}

/// The lawn a spec describes, as it was laid out: its bricks, which part
/// each is, and the ground under them (see [`crate::grass`]). `None` for
/// a spec that is no patch of grass.
///
/// As [`plant`] is for the other plants, and for the same askers: what a
/// brick of a lawn is made of in the game's file goes by its part.
pub fn lawn(spec: &Spec) -> Option<std::sync::Arc<crate::grass::Model>> {
    if spec.form != Form::Landscape {
        return None;
    }
    let spec = spec.snapped();
    let foot = *spec.points.first()?;
    let (lay, _) = tree_lay(&spec, foot).ok()?;
    let height = spec.rise.unwrap_or(crate::grass::USUAL_SIZE.0);
    Some(crate::grass::Model::new(&spec.grass, foot, height, spec.radius, &lay, spec.max_ext, Threads::available()))
}

/// The ground of the lawn a spec describes, as its last build left it
/// (see [`crate::grass::Model::kept_ground`]): `None` if it is not kept,
/// or is no patch of grass. Asked of a lawn just built, it is that build's
/// ground, which [`lawn`] lays the whole lawn out again for where the lawn
/// is too large to keep whole.
pub fn kept_lawn_ground(spec: &Spec) -> Option<std::sync::Arc<crate::grass::Ground>> {
    if spec.form != Form::Landscape {
        return None;
    }
    let spec = spec.snapped();
    let foot = *spec.points.first()?;
    let (lay, _) = tree_lay(&spec, foot).ok()?;
    crate::grass::Model::kept_ground(&spec.grass, foot, spec.radius, &lay)
}

/// The ground under the lawn a spec describes, without its bricks: how
/// high each cell of it is, how it slopes, and where water stands and
/// runs (see [`crate::grass::Ground`]). `None` for a spec that is no
/// patch of grass. A millisecond or two, where the bricks are several.
pub fn lawn_ground(spec: &Spec) -> Option<crate::grass::Ground> {
    if spec.form != Form::Landscape {
        return None;
    }
    let spec = spec.snapped();
    let foot = *spec.points.first()?;
    let (lay, _) = tree_lay(&spec, foot).ok()?;
    // (held to the room its build is: the ground keeps a cell for every
    // cell it covers, and the reach a lawn may ask for (`MAX_SPAN`) is a
    // ground of billions of them, which Randomize asked for before any
    // build could refuse it)
    lawn_room(&lay, spec.rise.unwrap_or(crate::grass::USUAL_SIZE.0), spec.radius, spec.most_cells).ok()?;
    Some(crate::grass::Ground::new(&spec.grass.clamped(), foot, spec.radius, &lay, Threads::available()))
}

/// The smooth closed curve a landscape's dots pull towards: the uniform
/// cubic B-spline of the outline, eight places to a side. It rounds each
/// corner off inside the outline, and passes near the dots without going
/// through them, which is what rounding a corner is; the Catmull-Rom curve
/// the spline form uses passes through every dot and bulges out between
/// them, keeping every corner and adding to it.
/// <https://en.wikipedia.org/wiki/B-spline#Cubic_B-Splines>
fn rounded(dots: &[DVec3]) -> Vec<DVec3> {
    let n = dots.len();
    (0..n)
        .flat_map(|i| {
            let [a, b, c, d] = [dots[(i + n - 1) % n], dots[i], dots[(i + 1) % n], dots[(i + 2) % n]];
            (0..8).map(move |k| {
                let t = k as f64 / 8.0;
                let (t2, t3) = (t * t, t * t * t);
                (a * (1.0 - t).powi(3) + b * (3.0 * t3 - 6.0 * t2 + 4.0) + c * (-3.0 * t3 + 3.0 * t2 + 3.0 * t + 1.0) + d * t3) / 6.0
            })
        })
        .collect()
}

/// A Landscape spec as an area inside its dots, as every landscape is
/// since 2026-11-19 (the user: "a landscape is always an area, never a
/// strip along a line"): one saved before, a strip reaching `radius` to
/// each side of a line or an outline reaching `radius` past its dots, has
/// dots round the area it covered, and no reach (see
/// `crate::grass::legacy_outline`), as has one whose outline was the
/// smooth curve through its dots (`protrude` false), which Curviness does
/// not draw. Its touches are where they were, so its ground is the ground
/// it had. Any other spec is left as it is, as is one of a single point:
/// no save had one, and it is a place to lay a new lawn round (the editor's
/// `lay_lawn`), which made an area here would be a speck the size of a
/// form's usual reach. (MCP's add_form reads its settings through
/// [`crate::report::parse_spec`] before it lays the lawn.)
pub fn landscape_area(spec: &mut Spec) {
    if spec.form != Form::Landscape || spec.points.len() < 2 {
        return;
    }
    if spec.closed && spec.points.len() > 2 && spec.radius <= 0.0 && spec.protrude {
        return;
    }
    let foot = spec.points[0];
    let Ok((lay, _)) = tree_lay(spec, foot) else { return };
    let outline = crate::grass::legacy_outline(&lay.run, lay.closed, spec.radius.max(0.0), foot);
    if outline.len() >= 3 {
        (spec.points, spec.radius, spec.closed, spec.protrude, spec.grass.curvy) = (outline, 0.0, true, true, 0);
    }
}

/// How high the ground of a patch of grass is at a place, over the floor
/// it lies on: for whoever flattens it to the height it has somewhere.
pub fn grass_ground(spec: &Spec, at: DVec3) -> f64 {
    let Some(foot) = spec.points.first().copied() else { return 0.0 };
    crate::tree::ground(&grass_touches(spec, foot), at - foot)
}

/// Whether a lawn along `lay`, its blades `height` long and reaching
/// `spread` to each side of its line, is within the cells a build may
/// have: refused as too large if not.
fn lawn_room(lay: &crate::tree::Lay, height: f64, spread: f64, most: i64) -> Result<(), BuildError> {
    let reach = (spread + height / 2.0) as i64 + 8;
    let run = lay.run.iter().fold((DVec3::MAX, DVec3::MIN), |(lo, hi), p| (lo.min(*p), hi.max(*p)));
    // (a floating island's underside hangs as far again under it as its share of the narrower width says)
    let hangs = lay.island.map_or(0, |share| (share * ((run.1 - run.0).truncate().min_element() + 2.0 * spread)) as i64);
    check_size(&[(run.1.x - run.0.x) as i64 / 2 + reach, (run.1.y - run.0.y) as i64 / 2 + reach, height as i64 + 8 + hangs], most)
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
mod tests {
    use super::*;
    use crate::orient::{Models, Solver};
    use crate::shapes::{shape_info, Kind, CUBE};
    use std::collections::HashSet;

    fn at(x: f64, y: f64, z: f64) -> DVec3 {
        DVec3::new(x + 0.5, y + 0.5, z + 0.5)
    }

    #[test]
    fn a_solid_box_with_sunk_mortar_is_a_core_of_mortar_under_a_shell_of_bricks() {
        for (style, size) in [("bricks", [24.0, 24.0, 24.0]), ("cobblestone", [24.0, 24.0, 24.0]), ("bricks", [40.0, 12.0, 30.0])] {
            let index = crate::pattern::STYLES.iter().position(|s| s.name == style).unwrap();
            let mosaic = crate::pattern::Mosaic { style: index, size: 2, bevel: false, border: 0, seed: 3, mortar: true, sunk: true, stagger: 50, upright: false, uneven: [0; 2] };
            let spec = Spec { form: Form::Cube, points: vec![at(0.0, 0.0, size[2] / 2.0)], radius: size[1] / 2.0, stretch: DVec3::new(size[0] / size[1], 1.0, size[2] / size[1]), fill: true, mosaic: Some(mosaic), ..Spec::default() };
            let built = check(&spec);
            let (lo, hi) = crate::shapes::bounds(&built.bricks).unwrap();
            let what = format!("{style} {size:?}");
            // the mortar is the core alone, a cell in from every face, and fills it
            let core: Vec<&CellBrick> = built.bricks.iter().zip(&built.shades).filter(|(_, s)| **s == 0).map(|(b, _)| b).collect();
            assert!(core.iter().all(|b| b.mask == CUBE && (0..3).all(|k| b.min[k] == lo[k] + 1 || b.min[k] > lo[k] + 1) && (0..3).all(|k| b.min[k] + b.ext[k] <= hi[k] - 1)), "{what}: mortar outside the core");
            let cells: i64 = core.iter().map(|b| b.ext.iter().map(|v| *v as i64).product::<i64>()).sum();
            assert_eq!(cells, (0..3).map(|k| (hi[k] - lo[k] - 2) as i64).product::<i64>(), "{what}: the core is not whole");
            // every other brick is the shell, in the outermost layer of some face, and the shell has gaps on every face for the mortar
            let outer = |b: &CellBrick| (0..3).any(|k| b.min[k] == lo[k] || b.min[k] + b.ext[k] == hi[k]);
            assert!(built.bricks.iter().zip(&built.shades).filter(|(_, s)| **s != 0).all(|(b, _)| outer(b) && (0..3).any(|k| b.ext[k] == 1 && (b.min[k] == lo[k] || b.min[k] == hi[k] - 1))), "{what}: a brick of the shell is not one cell deep at a face");
            for (axis, layer) in (0..3).flat_map(|k| [(k, lo[k]), (k, hi[k] - 1)]) {
                let face: i64 = built.bricks.iter().zip(&built.shades).filter(|(b, s)| **s != 0 && b.ext[axis] == 1 && b.min[axis] == layer).map(|(b, _)| (b.ext[0] * b.ext[1] * b.ext[2]) as i64).sum();
                let whole = (0..3).filter(|k| *k != axis).map(|k| (hi[k] - lo[k]) as i64).product::<i64>();
                assert!(face > whole / 3 && face < whole, "{what}: face {axis} at {layer} has {face} of {whole} cells of brick");
            }
        }
    }

    /// What every build must satisfy to be placeable in the game.
    fn check(spec: &Spec) -> Built {
        let built = &build(spec).unwrap_or_else(|e| panic!("{spec:?}: {e}"));
        assert!(!built.bricks.is_empty());
        let solver = Solver::new(&Models::default());
        // No room in two bricks. Two may share a cell and no room: the two
        // halves of a box cut along its diagonal, as along the crease of a
        // spun profile. So a cell two bricks share is sampled, at 27 points
        // clear of its faces and of the diagonals, and none may be in both.
        let holds = |b: &CellBrick, p: [f64; 3]| {
            let u = [0, 1, 2].map(|k| (p[k] - b.min[k] as f64) / b.ext[k] as f64);
            crate::shapes::inside_shape(shape_info(b.mask).unwrap(), u[0], u[1], u[2])
        };
        let mut seen: std::collections::HashMap<[i32; 3], Vec<&CellBrick>> = std::collections::HashMap::new();
        for b in &built.bricks {
            assert!(b.ext.iter().all(|&e| (1..=80).contains(&e)), "{b:?}");
            assert!(solver.place(b).is_some(), "{b:?} has no orientation");
            for z in 0..b.ext[2] {
                for y in 0..b.ext[1] {
                    for x in 0..b.ext[0] {
                        let cell = [b.min[0] + x, b.min[1] + y, b.min[2] + z];
                        let there = seen.entry(cell).or_default();
                        for other in there.iter() {
                            let shared = (0..27).any(|k| {
                                let p = [cell[0] as f64 + (k % 3) as f64 / 3.0 + 0.17, cell[1] as f64 + (k / 3 % 3) as f64 / 3.0 + 0.15, cell[2] as f64 + (k / 9) as f64 / 3.0 + 0.19];
                                holds(b, p) && holds(other, p)
                            });
                            assert!(!shared, "{b:?} overlaps {other:?}");
                        }
                        there.push(b);
                    }
                }
            }
        }
        // A sanity bound, not a target: these forms are a few cells thick, so
        // they are mostly surface, which is where all the disagreement is.
        assert!(
            built.error / built.solid < 0.25,
            "{:?}: error {} of {}",
            spec.form,
            built.error,
            built.solid
        );
        built.clone()
    }

    #[test]
    fn a_straight_band_is_exactly_its_thickness() {
        for thick in [1.0, 2.0, 3.0] {
            let spec = Spec {
                form: Form::Spline,
                points: vec![at(0.0, 0.0, 0.0), at(9.0, 0.0, 0.0)],
                thick,
                depth: 3,
                ..Spec::default()
            };
            let built = build(&spec).unwrap();
            assert_eq!(built.bricks.len(), 1, "thick {thick}: {:?}", built.bricks);
            let b = built.bricks[0];
            assert_eq!(b.mask, CUBE);
            // an odd band runs from the first cell's near face to the last
            // cell's far face; an even one sits half a cell back and ends on
            // the last cell's near face
            assert_eq!(b.ext[0], if thick == 2.0 { 9 } else { 10 });
            assert_eq!(b.min[0], 0);
            assert_eq!(b.ext[1], thick as i32);
            assert_eq!(b.ext[2], 3);
            assert_eq!(built.error, 0.0);
        }
    }

    #[test]
    fn a_round_arch_uses_stretched_ramps_and_stands_upright() {
        let spec = Spec {
            form: Form::Arch(ArchType::Round),
            points: vec![at(-12.0, 0.0, 0.0), at(12.0, 0.0, 0.0)],
            thick: 3.0,
            depth: 4,
            ..Spec::default()
        };
        let built = check(&spec);
        // flat across y: every brick is 4 deep in y and none is a corner piece
        assert!(built.bricks.iter().all(|b| b.ext[1] == 4));
        assert!(built
            .bricks
            .iter()
            .all(|b| matches!(shape_info(b.mask).unwrap().kind, Kind::Cube | Kind::Ramp)));
        assert!(built
            .bricks
            .iter()
            .any(|b| b.mask != CUBE && b.ext[0].max(b.ext[2]) >= 3));
        // the crown reaches a semicircle's height, and nothing dips below the feet
        let top = built
            .bricks
            .iter()
            .map(|b| b.min[2] + b.ext[2])
            .max()
            .unwrap();
        assert!((13..=15).contains(&top), "top {top}");
        assert!(built.bricks.iter().all(|b| b.min[2] >= 0));
    }

    #[test]
    fn every_form_builds_placeable_bricks() {
        let three = vec![at(-10.0, 0.0, 0.0), at(0.0, 0.0, 7.0), at(10.0, 0.0, 0.0)];
        let tilted = vec![at(-10.0, -3.0, 0.0), at(0.0, 2.0, 7.0), at(10.0, 6.0, 1.0)];
        let wavy = vec![
            at(-10.0, -3.0, 0.0),
            at(-3.0, 4.0, 5.0),
            at(4.0, -2.0, 9.0),
            at(10.0, 6.0, 1.0),
        ];
        let one = vec![at(0.0, 0.0, 0.0)];
        let base = Spec {
            thick: 3.0,
            depth: 3,
            radius: 9.0,
            ..Spec::default()
        };
        let specs = [
            Spec {
                form: Form::Arc,
                points: three.clone(),
                ..base.clone()
            },
            Spec {
                form: Form::Arc,
                points: three.clone(),
                closed: true,
                fill: true,
                ..base.clone()
            },
            Spec {
                form: Form::Arc,
                points: tilted.clone(),
                ..base.clone()
            },
            Spec {
                form: Form::Circle,
                points: one.clone(),
                ..base.clone()
            },
            Spec {
                form: Form::Circle,
                points: one.clone(),
                fill: true,
                plane: 0,
                ..base.clone()
            },
            Spec {
                form: Form::Arch(ArchType::Pointed),
                points: vec![three[0], three[2]],
                ..base.clone()
            },
            Spec {
                form: Form::Arch(ArchType::Triangular),
                points: vec![three[0], three[2]],
                fill: true,
                ..base.clone()
            },
            Spec {
                form: Form::Arch(ArchType::Catenary),
                points: vec![tilted[0], at(10.0, 6.0, 0.0)],
                ..base.clone()
            },
            Spec {
                form: Form::Spline,
                points: wavy.clone(),
                ..base.clone()
            },
            Spec {
                form: Form::Bezier,
                points: three.clone(),
                weights: vec![1.0, 3.0, 1.0],
                ..base.clone()
            },
            // 5 across: at 3 a round tube's nearest brick form is a square bar,
            // which is right but a quarter larger than the tube it stands for
            Spec {
                form: Form::Bezier,
                points: three.clone(),
                tube: true,
                thick: 5.0,
                ..base.clone()
            },
            Spec {
                form: Form::Sphere,
                points: one.clone(),
                fill: true,
                ..base.clone()
            },
            Spec {
                form: Form::Sphere,
                points: one.clone(),
                cut: Some((-0.5, f64::INFINITY)),
                ..base.clone()
            },
            Spec {
                form: Form::Sphere,
                points: one.clone(),
                fill: true,
                cut: Some((1.5, 5.5)),
                stretch: DVec3::new(1.0, 1.5, 0.8),
                ..base.clone()
            },
            Spec {
                form: Form::Circle,
                points: one.clone(),
                tube: true,
                ..base.clone()
            },
            Spec {
                form: Form::Revolve,
                points: vec![at(0.0, 0.0, 10.0), at(6.0, 0.0, 7.0), at(8.0, 0.0, 0.0)],
                ..base.clone()
            },
            Spec {
                form: Form::Revolve,
                points: vec![at(0.0, 0.0, 10.0), at(6.0, 0.0, 7.0), at(8.0, 0.0, 0.0)],
                fill: true,
                ..base.clone()
            },
        ];
        for spec in specs {
            check(&spec);
        }
    }

    #[test]
    fn a_hollow_dome_is_empty_inside_and_flat_underneath() {
        let spec = Spec {
            form: Form::Sphere,
            points: vec![at(0.0, 0.0, 0.0)],
            radius: 10.0,
            thick: 2.0,
            cut: Some((-0.5, f64::INFINITY)),
            ..Spec::default()
        };
        let built = check(&spec);
        assert!(
            built.bricks.iter().all(|b| b.min[2] >= 0),
            "something is below the base"
        );
        let covers = |c: [i32; 3]| {
            built
                .bricks
                .iter()
                .any(|b| (0..3).all(|i| c[i] >= b.min[i] && c[i] < b.min[i] + b.ext[i]))
        };
        assert!(!covers([0, 0, 3]), "the middle is not hollow");
        assert!(covers([0, 0, 9]), "the top is missing");
    }

    #[test]
    fn points_off_the_grid_build_the_same_as_their_snapped_selves() {
        let on = Spec {
            form: Form::Arc,
            points: vec![at(-10.0, 0.0, 0.0), at(0.0, 0.0, 7.0), at(10.0, 0.0, 0.0)],
            ..Spec::default()
        };
        let mut off = on.clone();
        for (p, d) in off.points.iter_mut().zip([0.2, -0.24, 0.13]) {
            *p += DVec3::new(d, -d, d / 2.0);
        }
        off.thick += 0.2;
        assert_eq!(off.snapped(), on);
        assert_eq!(build(&off).unwrap().bricks, build(&on).unwrap().bricks);
        // whole units: half cells stay where they are
        assert_eq!(snap(3.5), 3.5);
        assert_eq!(snap(3.3), 3.5);
        assert_eq!(snap(-0.2), 0.0);
    }

    #[test]
    fn a_coarser_grain_gives_fewer_larger_bricks() {
        let sphere = |grain: i32| {
            build(&Spec {
                form: Form::Sphere,
                points: vec![at(0.0, 0.0, 0.0)],
                radius: 16.0,
                fill: true,
                grain,
                ..Spec::default()
            })
            .unwrap()
        };
        let (fine, coarse) = (sphere(1), sphere(4));
        assert_eq!((fine.grain, coarse.grain), (1, 4));
        assert!(
            coarse.bricks.len() * 2 < fine.bricks.len(),
            "{} vs {}",
            coarse.bricks.len(),
            fine.bricks.len()
        );
        assert!(coarse
            .bricks
            .iter()
            .all(|b| b.min.iter().chain(&b.ext).all(|v| v % 4 == 0)));
        // the same form: its volume agrees, and the coarse fit is the rougher
        assert!(
            (coarse.solid / fine.solid - 1.0).abs() < 0.02,
            "{} vs {}",
            coarse.solid,
            fine.solid
        );
        assert!(coarse.error > fine.error);
        check(&Spec {
            form: Form::Arch(ArchType::Round),
            points: vec![at(-24.0, 0.0, 0.0), at(24.0, 0.0, 0.0)],
            thick: 6.0,
            depth: 6,
            grain: 3,
            ..Spec::default()
        });
    }

    #[test]
    fn a_pattern_is_laid_on_the_flat_faces_of_a_form_that_is_not_flat_all_over() {
        // A filled circle built as a round tube: a disc 8 deep with a rounded rim.
        let disc = |mosaic| Spec { form: Form::Circle, points: vec![DVec3::new(0.5, 0.5, 0.5)], radius: 30.0, thick: 8.0, depth: 8, fill: true, tube: true, plane: 2, mosaic, ..Spec::default() };
        let medallions = crate::pattern::STYLES.iter().position(|style| style.name == "medallions").unwrap();
        let plain = build(&disc(None)).unwrap();
        let built = build(&disc(Some(crate::pattern::Mosaic { style: medallions, size: 2, bevel: false, border: 0, seed: 5, mortar: true, sunk: false, stagger: -1, upright: false, uneven: [0; 2] }))).unwrap();
        assert!(plain.shades.is_empty() && plain.bricks.iter().any(|b| b.mask != CUBE), "the plain disc has no rounded rim to speak of");
        assert_eq!(built.shades.len(), built.bricks.len());
        // the pattern is there: several colours, on bricks that run the form's whole depth
        let (low, high) = (built.bricks.iter().map(|b| b.min[2]).min().unwrap(), built.bricks.iter().map(|b| b.min[2] + b.ext[2]).max().unwrap());
        let coloured: Vec<&CellBrick> = built.bricks.iter().zip(&built.shades).filter(|(_, shade)| **shade != 0).map(|(b, _)| b).collect();
        assert!(coloured.len() > 200 && coloured.iter().all(|b| b.min[2] == low && b.min[2] + b.ext[2] == high), "{} coloured bricks", coloured.len());
        assert!(built.shades.iter().collect::<HashSet<_>>().len() >= 3);
        // the rim is as it was: every sloped brick of the plain disc is still there, in the ground colour
        let sloped = |built: &Built| built.bricks.iter().filter(|b| b.mask != CUBE).map(|b| (b.mask, b.min, b.ext)).collect::<HashSet<_>>();
        assert!(sloped(&plain).is_subset(&sloped(&built)), "the rim was changed");
        assert!(built.bricks.iter().zip(&built.shades).filter(|(b, _)| b.mask != CUBE && sloped(&plain).contains(&(b.mask, b.min, b.ext))).all(|(_, shade)| *shade == 0));
        // the same room is filled as before: whole bricks, and the pattern's tiles cut in two, which are half a box each
        let cells = |built: &Built| built.bricks.iter().filter(|b| b.mask == CUBE).map(|b| b.ext.iter().product::<i32>()).sum::<i32>();
        let halves: i32 = built.bricks.iter().filter(|b| b.mask != CUBE && !sloped(&plain).contains(&(b.mask, b.min, b.ext))).map(|b| b.ext.iter().product::<i32>()).sum();
        assert_eq!(cells(&plain), cells(&built) + halves / 2);
        for (n, a) in built.bricks.iter().enumerate().filter(|(_, a)| a.mask == CUBE) {
            assert!(built.bricks[n + 1..].iter().filter(|b| b.mask == CUBE).all(|b| (0..3).any(|k| a.min[k] + a.ext[k] <= b.min[k] || b.min[k] + b.ext[k] <= a.min[k])), "two bricks share room");
        }
    }

    #[test]
    fn a_pattern_is_laid_on_the_sides_of_a_form_with_some_height() {
        // a block 40 by 30 and 12 high, as a filled closed outline, laid as planks
        let block = |depth: i32, mosaic| Spec { form: Form::Spline, points: vec![DVec3::new(-19.5, 0.5, 0.5), DVec3::new(20.5, 0.5, 0.5)], thick: 30.0, depth, plane: 2, mosaic, ..Spec::default() };
        let planks = crate::pattern::STYLES.iter().position(|style| style.name == "planks").unwrap();
        let laid = |depth: i32| build(&block(depth, Some(crate::pattern::Mosaic { style: planks, size: 2, bevel: false, border: 0, seed: 3, mortar: true, sunk: false, stagger: -1, upright: false, uneven: [0; 2] }))).unwrap();
        let (plain, built) = (build(&block(12, None)).unwrap(), laid(12));
        assert_eq!(built.shades.len(), built.bricks.len());
        let (lo, hi) = ([0, 1, 2].map(|k| built.bricks.iter().map(|b| b.min[k]).min().unwrap()), [0, 1, 2].map(|k| built.bricks.iter().map(|b| b.min[k] + b.ext[k]).max().unwrap()));
        // On each of the four sides, between the top cell and the bottom
        // one, the colours change going up the side: a pattern seen from
        // the side, where tiles pushed through from the top would give
        // every column of a side one colour from top to bottom.
        let colour_at = |cell: [i32; 3]| built.bricks.iter().zip(&built.shades).find(|(b, _)| (0..3).all(|k| cell[k] >= b.min[k] && cell[k] < b.min[k] + b.ext[k])).map(|(_, shade)| *shade);
        for (side, at) in [(0, lo[0]), (0, hi[0] - 1), (1, lo[1]), (1, hi[1] - 1)] {
            let other = 1 - side;
            let changing = (lo[other] + 2..hi[other] - 2).filter(|along| {
                let column: HashSet<Option<u8>> = (lo[2] + 1..hi[2] - 1).map(|up| { let mut cell = [0, 0, up]; (cell[side], cell[other]) = (at, *along); colour_at(cell) }).collect();
                assert!(!column.contains(&None), "a cell of the side is empty");
                column.len() > 1
            }).count();
            assert!(changing > 5, "side {side} at {at}: {changing} columns change colour going up");
        }
        // the same room is filled as with no pattern, each cell once
        let cells = |built: &Built| built.bricks.iter().map(|b| b.ext.iter().product::<i32>()).sum::<i32>();
        assert_eq!(cells(&built), cells(&plain));
        for (n, a) in built.bricks.iter().enumerate() {
            assert!(built.bricks[n + 1..].iter().all(|b| (0..3).any(|k| a.min[k] + a.ext[k] <= b.min[k] || b.min[k] + b.ext[k] <= a.min[k])), "two bricks share room");
        }
        // A wall of bevelled bricks six deep: its face is the bevelled
        // bricks' own tops, sloped, and not a layer of tiles laid over them.
        let bricks = crate::pattern::STYLES.iter().position(|style| style.name == "bricks").unwrap();
        let wall = build(&block(6, Some(crate::pattern::Mosaic { style: bricks, size: 2, bevel: true, border: 0, seed: 3, mortar: true, sunk: false, stagger: 50, upright: false, uneven: [0; 2] }))).unwrap();
        let face = wall.bricks.iter().map(|b| b.min[2] + b.ext[2]).max().unwrap();
        let tops: Vec<&CellBrick> = wall.bricks.iter().filter(|b| b.min[2] + b.ext[2] == face).collect();
        assert!(tops.iter().filter(|b| b.mask != CUBE).count() > 100 && wall.bricks.iter().zip(&wall.shades).filter(|(b, _)| b.min[2] + b.ext[2] == face).all(|(_, shade)| *shade != 0), "the wall's face was laid over");
        // a floor two deep has no sides to speak of: every brick runs through it
        let floor = laid(2);
        assert!(floor.bricks.iter().all(|b| b.min[2] == floor.bricks[0].min[2] && b.ext[2] == 2));
    }

    #[test]
    fn the_most_cells_a_form_may_span_is_its_own_and_not_the_programs() {
        // A box 400 by 400 by 250, 40 million cells: over the usual limit,
        // and within a raised one. A box is laid out and not fitted cell by
        // cell, so it is quick at either.
        let block = Spec { form: Form::Cube, points: vec![at(0.0, 0.0, 125.0)], radius: 200.0, stretch: DVec3::new(1.0, 1.0, 0.625), fill: true, grain: 1, ..Spec::default() };
        let refused = try_build(&block, false, Threads::available());
        assert!(matches!(refused, Err(BuildError::TooLarge { most: USUAL_MOST_CELLS, cells }) if cells > USUAL_MOST_CELLS), "{refused:?}");
        let raised = Spec { most_cells: 50_000_000, ..block.clone() };
        assert!(try_build(&raised, false, Threads::available()).is_ok_and(|b| !b.bricks.is_empty()));
        // and a small limit refuses what the usual one allows, saying the numbers
        let oak = Spec { form: Form::Tree, points: vec![DVec3::new(0.5, 0.5, 0.5)], radius: 30.0, rise: Some(60.0), grain: 1, tree: crate::tree::Tree::of(crate::tree::Kind::Oak), ..Spec::default() };
        assert!(try_build(&oak, false, Threads::available()).is_ok());
        let small = try_build(&Spec { most_cells: 20_000, ..oak.clone() }, false, Threads::available());
        assert!(matches!(small, Err(BuildError::TooLarge { most: 20_000, .. })), "{small:?}");
        assert!(String::from(small.unwrap_err()).contains("the most allowed is 20,000"));
        // a plant at an automatic size goes to larger bricks under it, as it does under the usual one
        let coarser = try_build(&Spec { most_cells: 20_000, grain: 0, ..oak.clone() }, false, Threads::available()).unwrap();
        assert!(coarser.grain > 1, "{}", coarser.grain);
        // The limit is the computer's and not the form's: a save is the same whatever it is.
        assert_eq!(crate::report::spec_text(&Spec { most_cells: 7, ..oak.clone() }), crate::report::spec_text(&oak));
        assert_eq!(crate::report::parse_spec(&crate::report::spec_text(&raised)).unwrap().most_cells, USUAL_MOST_CELLS);
    }

    #[test]
    fn a_limit_past_what_the_computer_has_is_refused_as_out_of_memory_and_does_not_stop_the_program() {
        // A million million cells, three bytes each, is more than any
        // computer's address space (2^47 bytes on today's 64-bit systems), so
        // this fails everywhere, however the system counts its memory.
        let asked = check_size(&[100_000, 100_000, 100_000], i64::MAX);
        assert!(matches!(asked, Err(BuildError::OutOfMemory { cells: 1_000_000_000_000_000, .. })), "{asked:?}");
        assert!(String::from(asked.unwrap_err()).contains("1,000,000,000,000,000 cells"));
        // within the usual limit nothing is asked of the computer
        assert_eq!(check_size(&[300, 300, 300], USUAL_MOST_CELLS), Ok(()));
        assert_eq!(grouped(41_000_000), "41,000,000");
        assert_eq!((grouped(0), grouped(999), grouped(1000), grouped(-12_345)), ("0".into(), "999".into(), "1,000".into(), "-12,345".into()));
    }

    #[test]
    fn a_tree_too_large_for_single_microbricks_is_built_at_a_larger_size() {
        let oak = |height: f64| Spec { form: Form::Tree, points: vec![DVec3::new(0.5, 0.5, 0.5)], radius: height * 0.55, rise: Some(height), tree: crate::tree::Tree { kind: crate::tree::Kind::Oak, ..Default::default() }, ..Spec::default() };
        // (at single microbricks it is over the limit of cells, and is refused)
        assert!(matches!(try_build(&Spec { grain: 1, ..oak(600.0) }, true, crate::par::Threads::available()), Err(BuildError::TooLarge { .. })));
        let built = build(&Spec { grain: 0, ..oak(600.0) }).unwrap();
        let top = built.bricks.iter().map(|b| (b.min[2] + b.ext[2]) * built.grain).max().unwrap();
        assert!(built.grain > 1 && top > 400, "grain {}, {top} tall", built.grain);
    }

    #[test]
    fn a_pattern_colours_a_form_and_does_not_reshape_it() {
        // a band 20 wide curving through a third of a turn, whose edges slant
        let band = |mosaic| Spec { form: Form::Spline, points: vec![DVec3::new(-61.5, 0.5, -0.5), DVec3::new(-3.5, 0.5, 6.5), DVec3::new(4.5, 0.5, 2.5), DVec3::new(47.5, 0.5, -42.5)], thick: 20.0, depth: 1, plane: 2, mosaic, ..Spec::default() };
        let medallions = crate::pattern::STYLES.iter().position(|style| style.name == "medallions").unwrap();
        let plain = build(&band(None)).unwrap();
        let built = build(&band(Some(crate::pattern::Mosaic { style: medallions, size: 2, bevel: false, border: 0, seed: 14, mortar: true, sunk: false, stagger: -1, upright: false, uneven: [0; 2] }))).unwrap();
        // as close to the form as it is plain, to the last figure
        assert_eq!((built.solid, built.error), (plain.solid, plain.error));
        // The sloped bricks of the edge are the plain form's own, each
        // whole or taken apart into smaller ones of its slope: every one
        // of the patterned form's lies inside one of the plain form's,
        // with the same shape, and none is longer than the longest there.
        let sloped = |built: &Built| built.bricks.iter().filter(|b| b.mask != CUBE).copied().collect::<Vec<CellBrick>>();
        let longest = |bricks: &[CellBrick]| bricks.iter().map(|b| b.ext[0].max(b.ext[1])).max().unwrap();
        assert!(longest(&sloped(&plain)) > 5, "the plain band has no long sloped brick to keep");
        let edge: Vec<CellBrick> = sloped(&built).into_iter().filter(|b| !sloped(&plain).iter().any(|whole| whole.mask == b.mask && (0..3).all(|k| whole.min[k] <= b.min[k] && b.min[k] + b.ext[k] <= whole.min[k] + whole.ext[k]))).collect();
        // (what is left are the pattern's own tiles cut in two, a cell each)
        assert!(edge.iter().all(|b| b.ext == [1, 1, 1]), "a sloped brick of the patterned band is not one of the plain band's: {:?}", edge.iter().find(|b| b.ext != [1, 1, 1]));
    }

    #[test]
    fn a_pattern_of_cut_tiles_measures_as_close_to_a_rounded_form_as_no_pattern() {
        // a disc with a rounded rim: the pattern is on its flat top and does not change its shape
        let disc = |mosaic| Spec { form: Form::Circle, points: vec![DVec3::new(0.5, 0.5, 0.5)], radius: 40.0, thick: 10.0, fill: true, tube: true, mosaic, ..Spec::default() };
        let medallions = crate::pattern::STYLES.iter().position(|style| style.name == "medallions").unwrap();
        let plain = build(&disc(None)).unwrap();
        let built = build(&disc(Some(crate::pattern::Mosaic { style: medallions, size: 2, bevel: false, border: 0, seed: 14, mortar: true, sunk: false, stagger: -1, upright: false, uneven: [0; 2] }))).unwrap();
        assert!(built.bricks.iter().any(|b| b.mask != CUBE && b.ext == [1, 1, built.bricks.iter().map(|b| b.ext[2]).max().unwrap()]), "no tile is cut in two");
        // (the very same figure: it is the form's bricks as they were before the pattern that are measured)
        assert!(built.error == plain.error && built.solid == plain.solid, "plain {} of {}, patterned {} of {}", plain.error, plain.solid, built.error, built.solid);
    }

    #[test]
    fn a_pattern_is_laid_at_single_microbricks_whatever_the_budget() {
        // (`grain: 0` is the brick size chosen by the budget, as the editor has it)
        // a floor 240 by 160 and 4 deep, which as a plain floor is a handful of bricks (a floor one deep is at single microbricks anyway: there is no coarser brick it can be built of)
        let floor = |mosaic| Spec { form: Form::Spline, points: vec![DVec3::new(-119.5, 0.5, 0.5), DVec3::new(120.5, 0.5, 0.5)], thick: 160.0, depth: 4, plane: 2, grain: 0, budget: 2500, mosaic, ..Spec::default() };
        let rug = crate::pattern::STYLES.iter().position(|style| style.name == "rug").unwrap();
        let built = build(&floor(Some(crate::pattern::Mosaic { style: rug, size: 2, bevel: false, border: 0, seed: 8, mortar: true, sunk: false, stagger: -1, upright: false, uneven: [0; 2] }))).unwrap();
        // Far over the budget, at the finest size: some 25,000 bricks. (Held
        // to the budget it is built of bricks 2 or more across and is under
        // 8,000. A flat form's `grain` says 1 either way, its bricks being
        // given in microbricks whatever size they were fitted at.)
        assert!(built.bricks.len() > 20_000, "{} bricks", built.bricks.len());
        assert_eq!(built.shades.len(), built.bricks.len());
    }

    #[test]
    fn automatic_grain_keeps_within_the_budget() {
        let sphere = |budget: usize| {
            build(&Spec {
                form: Form::Sphere,
                points: vec![at(0.0, 0.0, 0.0)],
                radius: 30.0,
                fill: true,
                grain: 0,
                budget,
                ..Spec::default()
            })
            .unwrap()
        };
        let roomy = sphere(1_000_000);
        assert_eq!(roomy.grain, 1, "with room to spare, the finest size");
        let tight = sphere(300);
        assert!(
            tight.grain > 1 && tight.bricks.len() <= 300,
            "grain {} gave {} bricks",
            tight.grain,
            tight.bricks.len()
        );
        // the finest that fits: one size finer would be over
        let finer = GRAINS[GRAINS.iter().position(|g| *g == tight.grain).unwrap() - 1];
        let over = build(&Spec {
            form: Form::Sphere,
            points: vec![at(0.0, 0.0, 0.0)],
            radius: 30.0,
            fill: true,
            grain: finer,
            ..Spec::default()
        })
        .unwrap();
        assert!(over.bricks.len() > 300);
        // a budget nothing can meet still builds, at the coarsest size allowed:
        // a solid sphere of radius 30 is kept at least 4 bricks to its radius
        assert_eq!(sphere(1).grain, 6);
    }

    #[test]
    fn automatic_grain_never_exceeds_the_thinnest_part() {
        // a shell 4 thick: its wall is to be at least two bricks thick
        let shell = Spec {
            form: Form::Sphere,
            points: vec![at(0.0, 0.0, 0.0)],
            radius: 30.0,
            thick: 4.0,
            fill: false,
            grain: 0,
            budget: 10,
            ..Spec::default()
        };
        let built = build(&shell).unwrap();
        assert_eq!(built.grain, 2);
        assert!(
            built.error / built.solid < 0.2,
            "error {} of {}",
            built.error,
            built.solid
        );
        assert_eq!(
            build(&Spec {
                thick: 2.0,
                ..shell.clone()
            })
            .unwrap()
            .grain,
            1
        );
        // and it is still a shell: hollow in the middle
        assert!(!built
            .bricks
            .iter()
            .any(|b| (0..3).all(|i| b.min[i] <= 0 && 0 < b.min[i] + b.ext[i])));
        // a band 1 thick stays at single microbricks however small the budget
        let band = Spec {
            form: Form::Arch(ArchType::Round),
            points: vec![at(-20.0, 0.0, 0.0), at(20.0, 0.0, 0.0)],
            thick: 1.0,
            depth: 6,
            grain: 0,
            budget: 1,
            ..Spec::default()
        };
        assert_eq!(build(&band).unwrap().grain, 1);
        // a band 6 thick could take bricks 3 across, but not at a depth of 4:
        // 4 is not a whole number of 3s, so it takes 2
        let deep = |depth: i32| {
            build(&Spec {
                thick: 6.0,
                depth,
                ..band.clone()
            })
            .unwrap()
        };
        assert_eq!(deep(6).grain, 3);
        assert_eq!(deep(4).grain, 2);
        assert!(
            deep(4).bricks.iter().all(|b| b.ext[1] == 4),
            "the depth is unchanged"
        );
        // a ring is a round solid, four bricks across at the least (see
        // `RING_BRICKS_ACROSS`), where a band or a tube along any other curve is two
        let ring = Spec { form: Form::Circle, points: vec![at(0.0, 0.0, 0.0)], radius: 60.0, thick: 16.0, tube: true, grain: 0, budget: 10, ..Spec::default() };
        assert_eq!(build(&ring).unwrap().grain, 4);
        assert_eq!(build(&Spec { thick: 12.0, ..ring.clone() }).unwrap().grain, 3);
        assert_eq!(build(&Spec { form: Form::Arch(ArchType::Round), points: vec![at(-60.0, 0.0, 0.0), at(60.0, 0.0, 0.0)], ..ring.clone() }).unwrap().grain, 8);
    }

    #[test]
    fn simplify_thins_flat_forms_and_leaves_volumes_alone() {
        let count = |form: Form, points: Vec<DVec3>, simplify: f64| {
            build(&Spec {
                form,
                points,
                radius: 12.0,
                thick: 3.0,
                fill: true,
                simplify,
                ..Spec::default()
            })
            .unwrap()
            .bricks
            .len()
        };
        let feet = vec![at(-12.0, 0.0, 0.0), at(12.0, 0.0, 0.0)];
        assert!(
            count(Form::Arch(ArchType::Round), feet.clone(), 0.5)
                < count(Form::Arch(ArchType::Round), feet, 0.0)
        );
        // a volume has no brick price: corner pieces are never worth one, and
        // without them a surface is pitted
        let centre = vec![at(0.0, 0.0, 0.0)];
        assert_eq!(
            count(Form::Sphere, centre.clone(), 0.5),
            count(Form::Sphere, centre, 0.0)
        );
    }

    /// From a saved report: where one long ramp ends and the next begins a
    /// cell away diagonally, the cell between them was left as a square step,
    /// because the form fills only a fifth of it. (Its feet were 16 cells
    /// apart until arches were moved apart and not aside to land on the
    /// lattice (see `lay_band`), which took that step away; 17 apart has one.)
    #[test]
    fn a_step_between_two_ramps_is_bridged() {
        let spec = Spec {
            form: Form::Arch(ArchType::Round),
            points: vec![at(-9.0, 0.0, 0.0), at(8.0, 0.0, 0.0)],
            rise: Some(8.0),
            thick: 2.0,
            depth: 2,
            simplify: 0.25,
            ..Spec::default()
        };
        let built = build(&spec).unwrap();
        for (x, mask) in [(-6, 0xaf), (5, 0x5f)] {
            let found = built
                .bricks
                .iter()
                .find(|b| b.min == [x, 0, 7] && b.ext == [1, 2, 1]);
            assert_eq!(
                found.map(|b| b.mask),
                Some(mask),
                "no ramp bridging the step at x = {x}: {:?}",
                built.bricks
            );
        }
        check(&spec);
    }

    #[test]
    fn depth_does_not_change_a_flat_forms_outline() {
        let outline = |depth: i32| {
            let spec = Spec {
                form: Form::Arch(ArchType::Round),
                points: vec![at(-8.0, 0.0, 0.0), at(8.0, 0.0, 0.0)],
                rise: Some(8.0),
                thick: 2.0,
                depth,
                simplify: 0.25,
                ..Spec::default()
            };
            let built = build(&spec).unwrap();
            assert!(built.bricks.iter().all(|b| b.ext[1] == depth));
            let mut pieces: Vec<_> = built
                .bricks
                .iter()
                .map(|b| (b.mask, b.min[0], b.min[2], b.ext[0], b.ext[2]))
                .collect();
            pieces.sort();
            pieces
        };
        let shallow = outline(1);
        for depth in [2, 5, 11, 40] {
            assert_eq!(outline(depth), shallow, "depth {depth}");
        }
    }

    /// From a saved report (rise 11.5): a symmetric arch came out with
    /// different bricks on its two sides. Then, from a picture (2026-11-17):
    /// an arch with its feet on cell centres, as the editor always places
    /// them (`floor() + 0.5`), came out with a hole at the crown, a brick
    /// hanging below it, and the ramps at its feet stacked in a sawtooth.
    /// The test had only tried feet on cell corners, which the editor never
    /// makes, so both are tried here, at an even and an odd span.
    #[test]
    fn a_symmetric_arch_is_fitted_symmetrically() {
        use std::collections::HashSet;
        let flip = |mask: u8| crate::shapes::mirror_mask(mask, 0);
        // feet given as they are, not through `at` (which adds half a cell),
        // all on cell centres as the editor places them: an even number of
        // cells apart (the first is where this test's feet always were), an
        // odd number, even again the other way round, and the arch of the picture
        for (left, right) in [(-7.5, 8.5), (-8.5, 8.5), (-8.5, 7.5), (-20.5, 20.5)] {
        // twice the arch's own middle, about which its bricks must mirror
        let twice = (left + right) as i32;
        for kind in crate::curves::ARCH_TYPES {
            for rise in (12..=40).map(|r| r as f64 / 2.0) {
                for (thick, depth) in [(2.0, 1), (8.0, 8)] {
                for simplify in [0.0, 0.25] {
                    let spec = Spec {
                        form: Form::Arch(kind),
                        points: vec![DVec3::new(left, 0.5, 30.5), DVec3::new(right, 0.5, 30.5)],
                        rise: Some(rise),
                        thick,
                        depth,
                        simplify,
                        ..Spec::default()
                    };
                    let built = build(&spec).unwrap();
                    // ramps must pair up exactly; cubes are merged in scan
                    // order, so for those it is the cells they cover that must
                    let ramps: HashSet<(u8, [i32; 3], [i32; 3])> = built
                        .bricks
                        .iter()
                        .filter(|b| b.mask != 0xff)
                        .map(|b| (b.mask, b.min, b.ext))
                        .collect();
                    let mut cubes = HashSet::new();
                    for b in built.bricks.iter().filter(|b| b.mask == 0xff) {
                        cubes.extend((0..b.ext[0]).flat_map(|x| {
                            (0..b.ext[2]).map(move |z| (b.min[0] + x, b.min[2] + z))
                        }));
                    }
                    let case = format!("feet {left} {right}, {kind:?} rise {rise} thick {thick} simplify {simplify}");
                    for &(mask, min, ext) in &ramps {
                        let mirrored = (flip(mask), [twice - min[0] - ext[0], min[1], min[2]], ext);
                        assert!(ramps.contains(&mirrored), "{case}: ramp {mask:#x} at {min:?} size {ext:?} has no mirror image");
                    }
                    for &(x, z) in &cubes {
                        assert!(cubes.contains(&(twice - x - 1, z)), "{case}: cube cell ({x}, {z}) has no mirror image");
                    }
                }
                }
            }
        }
        }
    }

    /// From a picture (2026-11-17): under the crown of an arch 41 across, two
    /// unit ramps met at its middle in a point hanging down from the soffit,
    /// where the arch's underside is at its highest. The half-full cells
    /// there had been made squares because the solid is above and beside
    /// them, which suits the top of a crown and not the underside of one
    /// (see `fit_planar`'s settling of half-full cells).
    #[test]
    fn nothing_hangs_from_the_middle_of_an_arch() {
        // a ramp with its whole top kept and its bottom edge on one side:
        // on the low x side 0xf5, on the high x side 0xfa
        for (left, right) in [(-20.5, 20.5), (-8.5, 8.5), (-14.5, 14.5)] {
            let twice = (left + right) as i32;
            for kind in crate::curves::ARCH_TYPES {
                for (thick, depth) in [(2.0, 1), (8.0, 8)] {
                    let spec = Spec { form: Form::Arch(kind), points: vec![DVec3::new(left, 0.5, 30.5), DVec3::new(right, 0.5, 30.5)], thick, depth, ..Spec::default() };
                    for b in build(&spec).unwrap().bricks {
                        let from_right = b.mask == 0xf5 && 2 * b.min[0] == twice;
                        let from_left = b.mask == 0xfa && 2 * (b.min[0] + b.ext[0]) == twice;
                        assert!(!from_right && !from_left, "feet {left} {right}, {kind:?} thick {thick}: ramp {:#x} at {:?} size {:?} points down at the middle", b.mask, b.min, b.ext);
                    }
                }
            }
        }
    }

    /// From saved reports 8 to 10: a thin round tube along an arc came out
    /// as hundreds of unit corner pieces.
    #[test]
    fn a_flat_tube_is_stacked_outlines_not_a_cloud_of_corner_pieces() {
        let arc = vec![
            at(-25.0, 0.0, -2.0),
            at(-1.0, 0.0, 17.0),
            at(19.0, 0.0, 1.0),
        ];
        let tube = |thick: f64| Spec {
            form: Form::Arc,
            points: arc.clone(),
            thick,
            tube: true,
            ..Spec::default()
        };
        let band = build(&Spec {
            tube: false,
            thick: 2.0,
            depth: 2,
            ..tube(2.0)
        })
        .unwrap();

        // 2 across, a round tube is as near a square band as bricks allow
        let thin = build(&tube(2.0)).unwrap();
        assert_eq!(thin.bricks.len(), band.bricks.len(), "was 265 bricks");
        assert!(thin
            .bricks
            .iter()
            .all(|b| matches!(shape_info(b.mask).unwrap().kind, Kind::Cube | Kind::Ramp)));
        assert!(
            thin.bricks.iter().all(|b| b.ext[1] == 2 && b.min[1] == 0),
            "{:?}",
            thin.bricks[0]
        );

        // 6 across: narrower layers outside, wider within, all in whole cells
        let thick = check(&Spec { protrude: true, ..tube(6.0) });
        // the six layers across y, cells -2 to 3: one narrow, four wide as one, one narrow
        let depths: HashSet<(i32, i32)> =
            thick.bricks.iter().map(|b| (b.min[1], b.ext[1])).collect();
        assert_eq!(depths, HashSet::from([(-2, 1), (-1, 4), (3, 1)]));
        assert!(
            thick.bricks.len() < 250,
            "{} bricks; the volume fit was 785",
            thick.bricks.len()
        );
        assert!(
            thick
                .bricks
                .iter()
                .any(|b| b.mask != CUBE && b.ext[0].max(b.ext[2]) >= 3),
            "no long ramps along the curve"
        );
        // measured against the true round tube, not against its own layers
        assert!(
            thick.solid > 0.0 && thick.error / thick.solid < 0.2,
            "error {} of {}",
            thick.error,
            thick.solid
        );

        // a tube that does not lie flat is still fitted as a volume
        let tilted = vec![at(-10.0, -3.0, 0.0), at(0.0, 2.0, 7.0), at(10.0, 6.0, 1.0)];
        assert!(build(&Spec {
            points: tilted,
            ..tube(4.0)
        })
        .unwrap()
        .bricks
        .iter()
        .any(|b| shape_info(b.mask).unwrap().kind == Kind::Tet));
    }

    /// From saved reports 13 and 15: a round tube built as bands side by
    /// side reads as narrow arches stuck on a wide one, and a torus fitted
    /// cell by cell is a third treads and risers.
    #[test]
    fn a_round_tube_is_a_pipe_with_chamfered_edges() {
        let stepped = |spec: &Spec| {
            let built = check(spec);
            let survey = crate::surface::survey(&Probe::new(spec, built.grain).unwrap(), &built).unwrap();
            (built, survey.stepped / survey.area)
        };
        let arch = Spec { form: Form::Arch(ArchType::Round), points: vec![at(-8.0, 0.0, 0.0), at(8.0, 0.0, 0.0)], thick: 6.5, tube: true, simplify: 0.25, ..Spec::default() };
        let (pipe, pipe_steps) = stepped(&arch);
        let (_, band_steps) = stepped(&Spec { protrude: true, ..arch.clone() });
        assert!(pipe_steps < 0.06 && band_steps > 0.25, "pipe {pipe_steps}, bands {band_steps}");
        // an octagon across: 6 cells wide, the outer 2 each side sloping
        let across: HashSet<(i32, i32)> = pipe.bricks.iter().map(|b| (b.min[1], b.ext[1])).collect();
        assert_eq!(across, HashSet::from([(-2, 2), (0, 2), (2, 2), (-2, 6)]), "{across:?}");
        for kind in [Kind::Ramp, Kind::Tet, Kind::Cut] {
            assert!(pipe.bricks.iter().any(|b| shape_info(b.mask).unwrap().kind == kind && b.ext[1] == 2 && b.min[1] != 0), "no {kind:?} in the chamfer");
        }
        // the same seen from either side, about the arch's own middle at
        // x = 0.5 (see `lay_band`), and from front and back
        let cells: HashSet<[i32; 3]> = pipe.bricks.iter().flat_map(|b| (0..b.ext[0]).flat_map(move |x| (0..b.ext[1]).flat_map(move |y| (0..b.ext[2]).map(move |z| [b.min[0] + x, b.min[1] + y, b.min[2] + z])))).collect();
        assert!(cells.iter().all(|c| cells.contains(&[-c[0], c[1], c[2]]) && cells.contains(&[c[0], 1 - c[1], c[2]])), "the pipe is lopsided");
        // a wall with no holes: every cell of the middle layers that is well inside the tube is built
        let probe = Probe::new(&arch, pipe.grain).unwrap();
        for z in 0..12 {
            for x in -12..12 {
                let centre = DVec3::new(x as f64 + 0.5, 0.5, z as f64 + 0.5);
                assert!(probe.distance(centre) > -1.0 || cells.contains(&[x, 0, z]), "a hole at {x}, {z}");
            }
        }

        // From saved report 18: a wide ring. Its top band is two cells wide
        // and runs diagonally for much of the way round, where it cannot be
        // fitted with slopes; built outwards from that band the chamfer was
        // lost there and the ring was 29% steps.
        let ring = Spec { form: Form::Circle, points: vec![at(-1.0, 0.0, 3.0)], radius: 19.0, thick: 6.5, tube: true, ..Spec::default() };
        let (_, wide_steps) = stepped(&ring);
        assert!(wide_steps < 0.03, "wide ring {wide_steps}");

        // a torus is a pipe along a circle
        let torus = Spec { form: Form::Circle, points: vec![at(0.0, 0.0, 0.0)], radius: 18.5, thick: 5.5, tube: true, ..Spec::default() };
        let (_, ring_steps) = stepped(&torus);
        let (_, cell_steps) = stepped(&Spec { wedges: false, ..torus.clone() });
        assert!(ring_steps < 0.06 && ring_steps < cell_steps / 2.0, "pipe {ring_steps}, cubes {cell_steps}");
    }

    #[test]
    fn a_flipped_form_is_the_mirror_image_brick_for_brick() {
        let dome = Spec { form: Form::Sphere, points: vec![at(0.0, 0.0, 4.0)], radius: 9.5, thick: 2.0, cut: Some((-0.5, f64::INFINITY)), ..Spec::default() };
        let arc = Spec { form: Form::Arc, points: vec![at(-9.0, 0.0, 0.0), at(-2.0, 0.0, 7.0), at(10.0, 0.0, 1.0)], thick: 2.0, ..Spec::default() };
        for (spec, axis) in [(dome, 2), (arc.clone(), 0), (arc, 2)] {
            let mut flip = [false; 3];
            flip[axis] = true;
            let flipped_spec = Spec { flip, ..spec.clone() };
            let (plain, flipped) = (build(&spec).unwrap(), check(&flipped_spec));
            assert_ne!(plain.bricks, flipped.bricks);
            // the dome's base is now its top; the arc's low end has changed sides
            let lo = spec.points.iter().map(|p| p[axis]).fold(f64::INFINITY, f64::min);
            let hi = spec.points.iter().map(|p| p[axis]).fold(f64::NEG_INFINITY, f64::max);
            let twice = (lo + hi).round() as i32;
            let mut back: Vec<CellBrick> = flipped.bricks.clone();
            for b in &mut back {
                b.min[axis] = twice - b.min[axis] - b.ext[axis];
                b.mask = crate::shapes::mirror_mask(b.mask, axis);
            }
            assert_eq!(back, plain.bricks);
            // and measured against the mirrored form, it fits exactly as well
            let measured = crate::report::analyse(&flipped_spec, &flipped).unwrap();
            let before = crate::report::analyse(&spec, &plain).unwrap();
            assert!((measured.missing + measured.extra - before.missing - before.extra).abs() < 1e-9);
        }
    }

    /// From saved report 22: an arch taller than a semicircle ends on feet
    /// cut at a slant, and its two feet came out as different bricks.
    #[test]
    fn a_horseshoe_arch_has_two_feet_alike() {
        let flip = |mask: u8| crate::shapes::mirror_mask(mask, 0);
        for (thick, tube) in [(7.0, false), (7.5, true), (3.0, false), (5.0, true)] {
            for rise in [20.0, 24.0, 27.0] {
                let spec = Spec { form: Form::Arch(ArchType::Round), points: vec![at(7.0, 0.0, 0.0), at(37.0, 0.0, 0.0)], rise: Some(rise), thick, depth: 1, tube, simplify: 0.25, ..Spec::default() };
                let built = check(&spec);
                let sloped: HashSet<(u8, [i32; 3], [i32; 3])> = built.bricks.iter().filter(|b| b.mask != CUBE).map(|b| (b.mask, b.min, b.ext)).collect();
                assert!(sloped.len() > 10);
                for &(mask, min, ext) in &sloped {
                    // the arch's middle is the plane x = 22.5
                    let mirrored = (flip(mask), [45 - min[0] - ext[0], min[1], min[2]], ext);
                    assert!(sloped.contains(&mirrored), "thick {thick} tube {tube} rise {rise}: {mask:#x} at {min:?} size {ext:?} has no mirror image");
                }
            }
        }
    }

    /// From saved report 23 and a screenshot of it: a torus of radius 38.5,
    /// 5.5 thick, had a row of unit triangles like saw teeth where its
    /// outline crosses each axis, and elsewhere alternated between two
    /// slopes instead of turning steadily.
    #[test]
    fn a_ring_turns_steadily_all_the_way_round() {
        for (radius, thick) in [(38.5, 5.5), (19.0, 6.5), (19.0, 3.0), (26.0, 4.0)] {
            let spec = Spec { form: Form::Circle, points: vec![at(0.0, 0.0, 1.0)], radius, thick, tube: true, ..Spec::default() };
            let built = check(&spec);
            // the wall's upright sloped pieces: one quarter of the outer outline,
            // in order round it, as the angle each side makes with the y axis
            let mid = built.bricks.iter().map(|b| b.min[2]).min().unwrap() + (thick as i32) / 2;
            let centre = built.bricks.iter().fold([i32::MAX, i32::MIN, i32::MAX, i32::MIN], |m, b| [m[0].min(b.min[0]), m[1].max(b.min[0] + b.ext[0]), m[2].min(b.min[1]), m[3].max(b.min[1] + b.ext[1])]);
            let (cx, cy) = ((centre[0] + centre[1]) as f64 / 2.0, (centre[2] + centre[3]) as f64 / 2.0);
            let mut sides: Vec<(f64, f64)> = built
                .bricks
                .iter()
                .filter(|b| b.min[2] <= mid && mid < b.min[2] + b.ext[2] && shape_info(b.mask).unwrap().kind == Kind::Ramp)
                .filter_map(|b| {
                    let (x, y) = (b.min[0] as f64 + b.ext[0] as f64 / 2.0 - cx, b.min[1] as f64 + b.ext[1] as f64 / 2.0 - cy);
                    (x > 0.0 && y > 0.0 && x.hypot(y) > radius).then(|| (y.atan2(x), (b.ext[0] as f64).atan2(b.ext[1] as f64).to_degrees()))
                })
                .collect();
            sides.sort_by(|a, b| a.0.total_cmp(&b.0));
            let slopes: Vec<f64> = sides.iter().map(|s| s.1.round()).collect();
            assert!(slopes.len() >= 5, "radius {radius}: only {} sloped sides in a quarter", slopes.len());
            assert!(slopes.windows(2).all(|w| w[0] <= w[1]), "radius {radius} thick {thick}: the outline's slopes go back and forth: {slopes:?}");
            // nearly upright where it leaves the x axis, nearly level at the y axis
            assert!(slopes[0] < 30.0 && slopes[slopes.len() - 1] > 60.0, "radius {radius} thick {thick}: {slopes:?}");
        }
    }

    #[test]
    fn a_circle_built_as_a_tube_stretches_and_fills() {
        let ring = Spec { form: Form::Circle, points: vec![at(0.0, 0.0, 0.0)], radius: 14.0, thick: 6.0, tube: true, simplify: 0.25, ..Spec::default() };
        let size = |built: &Built, k: usize| built.bricks.iter().map(|b| b.min[k] + b.ext[k]).max().unwrap() - built.bricks.iter().map(|b| b.min[k]).min().unwrap();
        let plain = check(&ring);
        assert_eq!([size(&plain, 0), size(&plain, 1), size(&plain, 2)], [34, 34, 6]);
        // stretched within its plane it is an ellipse, and across it a deeper or shallower tube
        let wide = check(&Spec { stretch: DVec3::new(1.5, 1.0, 1.0), ..ring.clone() });
        assert_eq!([size(&wide, 0), size(&wide, 1), size(&wide, 2)], [48, 34, 6]);
        let deep = check(&Spec { stretch: DVec3::new(1.0, 1.0, 2.0), ..ring.clone() });
        assert_eq!([size(&deep, 0), size(&deep, 1), size(&deep, 2)], [34, 34, 12]);
        let shallow = check(&Spec { stretch: DVec3::new(1.0, 1.0, 0.5), ..ring.clone() });
        assert_eq!(size(&shallow, 2), 3);
        for built in [&deep, &shallow] {
            assert!(built.bricks.iter().any(|b| shape_info(b.mask).unwrap().kind == Kind::Tet), "no chamfer left");
        }
        // facing x, its plane is y and z, and x is its depth
        let turned = check(&Spec { plane: 0, stretch: DVec3::new(2.0, 1.0, 1.5), ..ring.clone() });
        assert_eq!([size(&turned, 0), size(&turned, 1), size(&turned, 2)], [12, 34, 48]);
        // filled, the hole is gone and the rim is still rounded
        let filled = check(&Spec { fill: true, ..ring.clone() });
        let covers = |built: &Built, c: [i32; 3]| built.bricks.iter().any(|b| (0..3).all(|i| c[i] >= b.min[i] && c[i] < b.min[i] + b.ext[i]));
        assert!(covers(&filled, [0, 0, 0]) && !covers(&plain, [0, 0, 0]));
        assert_eq!([size(&filled, 0), size(&filled, 2)], [34, 6]);
        assert!(filled.bricks.iter().any(|b| shape_info(b.mask).unwrap().kind == Kind::Tet));
        assert!(filled.error / filled.solid < 0.05, "error {} of {}", filled.error, filled.solid);
    }

    #[test]
    fn a_pyramid_is_built_exactly_from_a_handful_of_bricks() {
        let spec = Spec { form: Form::Pyramid, points: vec![at(0.0, 0.0, 0.0)], radius: 8.5, rise: Some(8.0), fill: true, ..Spec::default() };
        let built = check(&spec);
        let kind = |k: Kind| built.bricks.iter().filter(|b| shape_info(b.mask).unwrap().kind == k).count();
        // centred in a cell: a hip on each ridge, a ramp on each side, a column up the middle
        assert_eq!((built.bricks.len(), kind(Kind::Hip), kind(Kind::Ramp), kind(Kind::Cube)), (9, 4, 4, 1));
        assert_eq!(built.bricks.iter().map(|b| b.min[2]).min(), Some(0));
        assert_eq!(built.bricks.iter().map(|b| b.min[2] + b.ext[2]).max(), Some(8));
        // exact: what little is measured is the sampling of sloped faces
        assert!(built.error / built.solid < 0.03, "error {} of {}", built.error, built.solid);
        let survey = crate::surface::survey(&Probe::new(&spec, built.grain).unwrap(), &built).unwrap();
        assert!(survey.stepped == 0.0 && survey.mean_angle < 2.0, "stepped {}, mean angle {}", survey.stepped, survey.mean_angle);
        // oblong, and flipped into a funnel
        let oblong = check(&Spec { stretch: DVec3::new(2.0, 1.0, 1.0), flip: [false, false, true], ..spec.clone() });
        let size = |k: usize| oblong.bricks.iter().map(|b| b.min[k] + b.ext[k]).max().unwrap() - oblong.bricks.iter().map(|b| b.min[k]).min().unwrap();
        assert_eq!([size(0), size(1), size(2)], [35, 17, 8]);
        // with cubes alone it is still a pyramid, in steps
        let steps = check(&Spec { wedges: false, ..spec.clone() });
        assert!(steps.bricks.iter().all(|b| b.mask == CUBE) && steps.bricks.len() >= 6);
        // Not filled, it is a tent: the same outside, a valley up each
        // inside ridge, and still exactly the form it is measured against.
        let tent = check(&Spec { radius: 12.5, rise: Some(12.0), thick: 4.0, fill: false, ..spec.clone() });
        let of = |k: Kind| tent.bricks.iter().filter(|b| shape_info(b.mask).unwrap().kind == k).count();
        assert!(of(Kind::Hip) >= 4 && of(Kind::Inner) >= 4, "{} hips, {} inner corners", of(Kind::Hip), of(Kind::Inner));
        assert!(tent.error < 0.01 * tent.solid, "a tent {} wrong of {}", tent.error, tent.solid);
        let whole = check(&Spec { radius: 12.5, rise: Some(12.0), fill: true, ..spec.clone() });
        assert!(tent.solid < 0.8 * whole.solid, "the tent is not hollow: {} of {}", tent.solid, whole.solid);
    }

    /// From saved report 24: a hollow turned form, fitted cell by cell, was
    /// a quarter treads and risers.
    #[test]
    fn a_turned_form_is_sloped_rings_not_a_staircase() {
        let stepped = |spec: &Spec| {
            let built = check(spec);
            let survey = crate::surface::survey(&Probe::new(spec, built.grain).unwrap(), &built).unwrap();
            (built, survey.stepped / survey.area)
        };
        let bell = Spec { form: Form::Revolve, points: vec![at(0.0, 0.0, 29.0), at(17.0, 0.0, 9.0), at(24.0, 0.0, 16.0)], thick: 3.5, fill: false, simplify: 0.25, ..Spec::default() };
        let (built, steps) = stepped(&bell);
        // (0.118 while the lip's crest and the groove inside it were whole cubes)
        assert!(steps < 0.08, "the bell is {steps} steps");
        for kind in [Kind::Ramp, Kind::Tet, Kind::Cut] {
            assert!(built.bricks.iter().any(|b| shape_info(b.mask).unwrap().kind == kind), "no {kind:?}");
        }
        // the same all the way round: mirrored in x and in y, and with the two exchanged
        let cells: HashSet<[i32; 3]> = built.bricks.iter().flat_map(|b| (0..b.ext[0]).flat_map(move |x| (0..b.ext[1]).flat_map(move |y| (0..b.ext[2]).map(move |z| [b.min[0] + x, b.min[1] + y, b.min[2] + z])))).collect();
        assert!(cells.iter().all(|c| cells.contains(&[-c[0], c[1], c[2]]) && cells.contains(&[c[0], -c[1], c[2]]) && cells.contains(&[c[1], c[0], c[2]])), "the bell is not the same all round");
        // Built for a drag it is laid out, sloped rings and all, but not
        // measured; and the two ways it can be laid out are measured as one
        // way alone would be.
        let quick = build_as(&bell, false).unwrap();
        assert!(quick.unmeasured && quick.error == 0.0 && quick.bricks.iter().any(|b| b.mask != CUBE));
        assert!(!built.unmeasured && built.error > 0.0);
        let (volume, wrong) = crate::report::measure(&Probe::new(&bell, built.grain).unwrap(), &built, Threads::available()).unwrap();
        assert!((volume - built.solid).abs() < 1e-9 && (wrong - built.error).abs() < 1e-9, "measured apart {wrong} of {volume}, together {} of {}", built.error, built.solid);
        // solid, and a plain dome's profile
        let (_, solid) = stepped(&Spec { fill: true, ..bell.clone() });
        let (_, dome) = stepped(&Spec { points: vec![at(0.0, 0.0, 14.0), at(9.0, 0.0, 11.0), at(14.0, 0.0, 0.0)], fill: true, ..bell.clone() });
        assert!(solid < 0.1 && dome < 0.06, "solid {solid}, dome {dome}");
        // cubes alone are still the staircase, and an axis between the two grids is still fitted cell by cell
        let (_, cubes) = stepped(&Spec { wedges: false, ..bell.clone() });
        assert!(cubes > 0.4, "cubes {cubes}");
        check(&Spec { points: vec![DVec3::new(0.5, 0.0, 14.5), DVec3::new(9.5, 0.0, 11.5), DVec3::new(14.5, 0.0, 0.5)], fill: true, ..bell.clone() });
        // Shells with creases: a bowl with a lip turned outwards, and a
        // vase with a neck and a flared mouth. The crest of each lip, where
        // the outer face and the hollow's wall end on one circle, was a ring
        // of whole cubes until the two shared an outline there (9.5% and
        // 6.0% stepped).
        let (_, bowl) = stepped(&Spec { points: vec![at(0.0, 0.0, 4.0), at(14.0, 0.0, 6.0), at(22.0, 0.0, 14.0), at(21.0, 0.0, 22.0), at(26.0, 0.0, 25.0)], thick: 3.0, ..bell.clone() });
        let (_, vase) = stepped(&Spec { points: vec![at(0.0, 0.0, 3.0), at(9.0, 0.0, 3.0), at(17.0, 0.0, 18.0), at(8.0, 0.0, 30.0), at(6.0, 0.0, 35.0), at(13.0, 0.0, 42.0)], thick: 3.0, ..bell });
        assert!(bowl < 0.085 && vase < 0.05, "bowl {bowl}, vase {vase}");
    }

    /// A spline through points at different heights that also wander from
    /// side to side lies in no plane of the grid. It is fitted cell by cell
    /// along its curve, as a band or a tube, mirrored or not. (A flat curve
    /// pulled out of its plane by an added point was once raised in columns
    /// between two sloped surfaces. That went with added points on every
    /// form but grass, and a curve like this one never came that way.)
    #[test]
    fn a_curve_in_no_plane_is_fitted_along_it() {
        let points = vec![at(-15.0, 0.0, 0.0), at(-5.0, 6.0, 8.0), at(5.0, -4.0, 16.0), at(15.0, 3.0, 4.0)];
        for (tube, mirror) in [(false, [false; 3]), (true, [false; 3]), (false, [false, false, true]), (true, [true, false, false])] {
            let spec = Spec { form: Form::Spline, points: points.clone(), thick: 4.0, depth: 3, tube, mirror, ..Spec::default() };
            let built = check(&spec);
            let span = |k: usize| (built.bricks.iter().map(|b| b.min[k]).min().unwrap(), built.bricks.iter().map(|b| b.min[k] + b.ext[k]).max().unwrap());
            if mirror == [false; 3] {
                // from below its lowest point to above its highest, and across the other two axes
                let ((west, east), (south, north), (low, high)) = (span(0), span(1), span(2));
                assert!(west <= -15 && east >= 16 && low <= 0 && high >= 17 && south <= -4 && north >= 7, "tube {tube}: x {west} to {east}, y {south} to {north}, z {low} to {high}");
            } else {
                // about as far to each side of the mirror, half way between its points' lowest and highest: x 0.5, z 8.5
                // (to a cell: a curve fitted cell by cell is not held to its own mirror image brick for brick)
                let (axis, twice) = if mirror[0] { (0, 1) } else { (2, 17) };
                let (from, to) = span(axis);
                assert!((from + to - twice).abs() <= 1, "tube {tube}, mirror {mirror:?}: from {from} to {to}");
            }
            // every brick on the curve: its middle no more than a cell outside the form
            let probe = Probe::new(&spec, built.grain).unwrap();
            for b in &built.bricks {
                let middle = DVec3::from_array([0, 1, 2].map(|k| b.min[k] as f64 + b.ext[k] as f64 / 2.0));
                assert!(probe.distance(middle) < 1.0, "tube {tube}, mirror {mirror:?}: {b:?} stands off the curve");
            }
        }
    }

    #[test]
    fn no_brick_is_longer_than_the_longest_allowed() {
        // large forms of every kind, with the longest brick set well below
        // what each would otherwise use
        let longest = 12;
        let base = Spec { max_ext: longest, ..Spec::default() };
        let forms = [
            ("sphere", Spec { form: Form::Sphere, points: vec![at(0.0, 0.0, 0.0)], radius: 60.0, fill: true, ..base.clone() }),
            ("shell", Spec { form: Form::Sphere, points: vec![at(0.0, 0.0, 0.0)], radius: 40.0, thick: 4.0, fill: false, ..base.clone() }),
            ("pyramid", Spec { form: Form::Pyramid, points: vec![at(0.0, 0.0, 0.0)], radius: 60.0, fill: true, ..base.clone() }),
            ("tent", Spec { form: Form::Pyramid, points: vec![at(0.0, 0.0, 0.0)], radius: 60.0, thick: 4.0, fill: false, ..base.clone() }),
            ("arch", Spec { form: Form::Arch(ArchType::Round), points: vec![at(-60.0, 0.0, 0.0), at(60.0, 0.0, 0.0)], thick: 6.0, depth: 40, ..base.clone() }),
            ("disc", Spec { form: Form::Circle, points: vec![at(0.0, 0.0, 0.0)], radius: 60.0, thick: 4.0, depth: 30, fill: true, ..base.clone() }),
            ("torus", Spec { form: Form::Circle, points: vec![at(0.0, 0.0, 0.0)], radius: 60.0, thick: 10.0, tube: true, ..base.clone() }),
            ("bell", Spec { form: Form::Revolve, points: vec![at(0.0, 0.0, 60.0), at(30.0, 0.0, 40.0), at(50.0, 0.0, 0.0)], thick: 4.0, ..base.clone() }),
        ];
        for (name, spec) in forms {
            let built = build(&spec).unwrap_or_else(|e| panic!("{name}: {e}"));
            let worst = built.bricks.iter().flat_map(|b| b.ext).max().unwrap();
            assert!(worst <= longest, "{name}: a brick {worst} long at brick size {}, with {longest} allowed", built.grain);
        }
    }

    #[test]
    fn a_turned_form_is_the_same_bricks_facing_another_way() {
        use crate::shapes::{compose, quarter};
        let pyramid = Spec { form: Form::Pyramid, points: vec![at(3.0, -2.0, 5.0)], radius: 6.5, rise: Some(9.0), fill: true, ..Spec::default() };
        let upright = build(&pyramid).unwrap();
        // a quarter turn about x: what stood up along z lies along y
        let lying = Spec { turned: quarter(0), ..pyramid.clone() };
        let built = check(&lying);
        let span = |b: &Built, k: usize| b.bricks.iter().map(|p| p.min[k] + p.ext[k]).max().unwrap() - b.bricks.iter().map(|p| p.min[k]).min().unwrap();
        assert_eq!([span(&built, 0), span(&built, 1), span(&built, 2)], [span(&upright, 0), span(&upright, 2), span(&upright, 1)]);
        assert_eq!(built.bricks.len(), upright.bricks.len());
        // as well fitted lying down as standing: measured against the form as it now faces
        assert!((built.error - upright.error).abs() < 1e-6 && (built.solid - upright.solid).abs() < 1e-6);
        // four quarter turns, one after another, are the form as it was
        let round = (0..4).fold(crate::shapes::UPRIGHT, |o, _| compose(o, quarter(2)));
        let mut again = build(&Spec { turned: round, ..pyramid.clone() }).unwrap().bricks;
        let mut first = upright.bricks.clone();
        again.sort_by_key(|b| (b.min, b.ext, b.mask));
        first.sort_by_key(|b| (b.min, b.ext, b.mask));
        assert_eq!(again, first);
        // a point of the form goes where the turn says, and comes back
        let turn = Turn::of(&lying);
        let p = DVec3::new(1.25, -4.0, 9.5);
        assert!((turn.back(turn.point(p)) - p).length() < 1e-12);
        assert!((turn.point(p) - turn.point(DVec3::ZERO) - turn.back_way(turn.back_way(turn.back_way(p)))).length() < 1e-12, "three turns back are one turn on");
    }

    #[test]
    fn a_mirrored_form_is_its_low_side_twice() {
        // an arch with one foot two cells higher than the other
        let lopsided = Spec { form: Form::Arch(ArchType::Round), points: vec![at(-12.0, 0.0, -2.0), at(16.0, 0.0, 0.0)], thick: 3.0, ..Spec::default() };
        let cells = |b: &Built| -> HashSet<[i32; 3]> { b.bricks.iter().flat_map(|k| (0..k.ext[0]).flat_map(move |x| (0..k.ext[1]).flat_map(move |y| (0..k.ext[2]).map(move |z| [k.min[0] + x, k.min[1] + y, k.min[2] + z])))).collect() };
        // the middle of its points along x is 2.5, so cell x has its image at 4 - x
        let same_both_sides = |c: &HashSet<[i32; 3]>| c.iter().all(|p| c.contains(&[4 - p[0], p[1], p[2]]));
        let plain = cells(&build(&lopsided).unwrap());
        assert!(!same_both_sides(&plain), "the arch was symmetric to begin with");
        let fixed = check(&Spec { mirror: [true, false, false], ..lopsided.clone() });
        let both = cells(&fixed);
        assert!(same_both_sides(&both), "the mirrored arch is not the same on both sides");
        // its low side is the arch's own low side, foot and all
        let lowest = |c: &HashSet<[i32; 3]>, side: fn(i32) -> bool| c.iter().filter(|p| side(p[0])).map(|p| p[2]).min().unwrap();
        assert_eq!(lowest(&both, |x| x < -6), lowest(&plain, |x| x < -6));
        assert_eq!(lowest(&both, |x| x > 10), lowest(&plain, |x| x < -6), "the far foot is not the near foot's image");
        // and brick for brick, not only cell for cell
        let mut left: Vec<(u8, [i32; 3], [i32; 3])> = fixed.bricks.iter().map(|b| (b.mask, b.min, b.ext)).collect();
        let mut right: Vec<(u8, [i32; 3], [i32; 3])> = fixed.bricks.iter().map(|b| ((0..8u8).fold(0u8, |m, c| m | (b.mask >> c & 1) << (c ^ 1)), [5 - b.min[0] - b.ext[0], b.min[1], b.min[2]], b.ext)).collect();
        left.sort();
        right.sort();
        assert_eq!(left, right);

        // the curve itself: an open one kept from whichever end is low, a closed one round its low side
        let open = [DVec3::new(-4.0, 0.0, 0.0), DVec3::new(0.0, 0.0, 3.0), DVec3::new(2.0, 0.0, 5.0), DVec3::new(6.0, 0.0, 9.0)];
        let made = mirrored(&open, false, 0, 1.0);
        assert_eq!((made[0], made[made.len() - 1]), (open[0], DVec3::new(6.0, 0.0, 0.0)));
        assert!(made.iter().zip(made.iter().rev()).all(|(p, q)| (p.x + q.x - 2.0).abs() < 1e-9 && (p.z - q.z).abs() < 1e-9));
        let turned: Vec<DVec3> = open.iter().rev().copied().collect();
        assert_eq!(mirrored(&turned, false, 0, 1.0), made);
        let square = [DVec3::new(-3.0, 0.0, 0.0), DVec3::new(5.0, 0.0, 0.0), DVec3::new(5.0, 0.0, 4.0), DVec3::new(-3.0, 0.0, 2.0)];
        let made = mirrored(&square, true, 0, 0.0);
        assert!(made.iter().all(|p| made.iter().any(|q| (p.x + q.x).abs() < 1e-9 && (p.z - q.z).abs() < 1e-9)) && made.iter().any(|p| p.x == 3.0));
        // crossing the middle three times, there is no one low side: left as it is
        let wavy = [DVec3::new(-2.0, 0.0, 0.0), DVec3::new(2.0, 0.0, 1.0), DVec3::new(-2.0, 0.0, 2.0), DVec3::new(2.0, 0.0, 3.0)];
        assert_eq!(mirrored(&wavy, false, 0, 0.0), wavy.to_vec());
        // and mirrored along the axis it lies flat across, a flat curve is
        // left as it is, on either side of the mirror: it never leaves its
        // plane (see `curve`)
        for plane in [-1.0, 0.0, 1.0] {
            assert_eq!(mirrored(&open, false, 1, plane), open.to_vec());
            assert_eq!(mirrored(&square, true, 1, plane), square.to_vec());
        }
    }

    #[test]
    fn fix_symmetry_makes_the_high_side_the_mirror_of_the_low() {
        // a ball of radius 6 about the origin, in eight like corners
        let ball = |p: DVec3| p.length() - 6.0;
        let whole: Vec<CellBrick> = (0..8)
            .map(|c| CellBrick { special: Special::NONE, mask: CUBE, min: [0, 1, 2].map(|k| if c >> k & 1 == 1 { 0 } else { -4 }), ext: [4; 3] })
            .collect();
        // already symmetric: nothing to do
        let mut bricks = whole.clone();
        assert!(!symmetrise(&mut bricks, &ball));
        assert_eq!(bricks, whole);
        // one high corner turned into a ramp, another lost: both put right, from the low side
        let mut bricks = whole.clone();
        bricks[7].mask = 0x77;
        bricks.remove(3);
        assert!(symmetrise(&mut bricks, &ball));
        let mut found = bricks.clone();
        found.sort_by_key(|b| b.min);
        let mut expected = whole.clone();
        expected.sort_by_key(|b| b.min);
        assert_eq!(found, expected);
        // a form that is not symmetric along an axis is left alone along it
        let lopsided = |p: DVec3| (p - DVec3::new(0.0, 0.0, 1.5)).length() - 6.0;
        let mut bricks = whole.clone();
        for b in bricks.iter_mut().filter(|b| b.min[2] == 0) {
            b.ext[2] = 2; // the top half as thick, all four corners alike
        }
        let short = bricks.clone();
        assert!(!symmetrise(&mut bricks, &lopsided));
        assert_eq!(bricks, short);
        // and through a whole build it changes nothing where the fit is already symmetric
        let arch = Spec { form: Form::Arch(ArchType::Round), points: vec![at(-8.0, 0.0, 0.0), at(8.0, 0.0, 0.0)], thick: 3.0, ..Spec::default() };
        let mut plain = build(&arch).unwrap().bricks;
        let mut fixed = check(&Spec { symmetric: true, ..arch.clone() }).bricks;
        plain.sort_by_key(|b| (b.min, b.ext, b.mask));
        fixed.sort_by_key(|b| (b.min, b.ext, b.mask));
        assert_eq!(plain, fixed);
    }

    #[test]
    fn problems_are_reported_not_built() {
        let err = |spec: Spec| build(&spec).unwrap_err();
        assert!(err(Spec {
            form: Form::Arc,
            points: vec![at(0.0, 0.0, 0.0)],
            ..Spec::default()
        })
        .contains("3 points"));
        let line = vec![at(0.0, 0.0, 0.0), at(1.0, 0.0, 0.0), at(2.0, 0.0, 0.0)];
        assert!(err(Spec {
            form: Form::Arc,
            points: line,
            ..Spec::default()
        })
        .contains("straight line"));
        assert!(err(Spec {
            form: Form::Sphere,
            points: vec![at(0.0, 0.0, 0.0)],
            radius: 5000.0,
            ..Spec::default()
        })
        .contains("too large"));
        // Past the span a form may be (25,000 since 2026-11-18, the user's
        // ceiling), refused by name; within it but too many cells, refused
        // as too large, and soon: a sphere, and a lawn whose ground is not
        // even worked out (`lawn_ground`), which Randomize asked for before
        // any build could refuse it.
        let started = std::time::Instant::now();
        assert!(err(Spec { form: Form::Sphere, points: vec![at(0.5, 0.5, 0.5)], radius: MAX_SPAN + 1.0, ..Spec::default() }).contains("more than 25000 microbricks"));
        assert!(err(Spec { form: Form::Sphere, points: vec![at(0.5, 0.5, 0.5)], radius: 20_000.0, ..Spec::default() }).contains("too large"));
        let lawn = Spec { form: Form::Landscape, points: vec![at(-20.5, 0.5, 0.5), at(20.5, 0.5, 0.5)], radius: 20_000.0, rise: Some(5.0), ..Spec::default() };
        assert!(err(lawn.clone()).contains("too large") && lawn_ground(&lawn).is_none());
        assert!(lawn_ground(&Spec { radius: 40.0, ..lawn }).is_some());
        assert!(started.elapsed().as_secs() < 20, "refusing took {:?}", started.elapsed());
        // a point flung far away is refused at once, whatever the form: these
        // used to run out of memory building the curve before any size check
        let far = vec![at(0.0, 0.0, 0.0), at(3.0e7, 0.0, 2.0e6)];
        for (form, tube) in [
            (Form::Arch(ArchType::Round), false),
            (Form::Spline, false),
            (Form::Spline, true),
            (Form::Bezier, true),
            (Form::Revolve, false),
        ] {
            let started = std::time::Instant::now();
            assert!(
                err(Spec {
                    form,
                    tube,
                    points: far.clone(),
                    ..Spec::default()
                })
                .contains("too large"),
                "{form:?}"
            );
            assert!(
                started.elapsed().as_millis() < 200,
                "{form:?} took {:?} to refuse",
                started.elapsed()
            );
        }
        assert!(err(Spec {
            form: Form::Arch(ArchType::Round),
            points: vec![at(-8.0, 0.0, 0.0), at(8.0, 0.0, 0.0)],
            rise: Some(1.0e6),
            ..Spec::default()
        })
        .contains("too large"));
        assert!(err(Spec {
            form: Form::Sphere,
            points: vec![at(0.0, 0.0, 0.0)],
            radius: f64::NAN,
            ..Spec::default()
        })
        .contains("positive"));
    }

    /// Forms of every kind that shares work out over threads, each small
    /// enough to build in a few milliseconds.
    fn forms_built_on_threads() -> Vec<(&'static str, Spec)> {
        use crate::pattern::{Mosaic, Stones};
        let ball = Spec { form: Form::Sphere, points: vec![at(0.0, 0.0, 0.0)], radius: 14.0, fill: true, ..Spec::default() };
        let ring = Spec { form: Form::Circle, points: vec![at(0.0, 0.0, 0.0)], radius: 24.0, thick: 6.0, tube: true, ..Spec::default() };
        // a curve through points at different heights and across both of the other axes, in no plane
        let climbing: Vec<DVec3> = vec![at(-24.0, 0.0, 0.0), at(-8.0, 10.0, 6.0), at(8.0, -6.0, 14.0), at(24.0, 4.0, 5.0)];
        let wavy: Vec<DVec3> = (0..5).map(|i| at(i as f64 * 20.0 - 40.0, if i % 2 == 0 { -8.0 } else { 8.0 }, 0.0)).collect();
        let band = Spec { form: Form::Spline, points: wavy, thick: 14.0, depth: 2, ..Spec::default() };
        let floor = Spec { form: Form::Circle, points: vec![at(0.0, 0.0, 0.0)], radius: 26.0, fill: true, depth: 3, ..Spec::default() };
        let mosaic = |style: usize| Mosaic { style, size: 2, bevel: false, border: 1, seed: 5, mortar: true, sunk: false, stagger: -1, upright: false, uneven: [40, 30] };
        let cube = Spec { form: Form::Cube, points: vec![at(0.0, 0.0, 0.0)], radius: 13.0, stretch: DVec3::new(1.5, 1.0, 0.6), fill: true, ..Spec::default() };
        vec![
            // measured layer by layer
            ("solid sphere", ball.clone()),
            ("ellipsoid, brick size chosen for it", Spec { stretch: DVec3::new(1.0, 0.7, 1.3), grain: 0, budget: 300, ..ball.clone() }),
            // fitted cell by cell, a row of blocks at a time
            ("thin hollow sphere", Spec { fill: false, thick: 2.0, ..ball.clone() }),
            // circles fitted together
            ("bell", Spec { form: Form::Revolve, points: vec![at(0.0, 0.0, 29.0), at(17.0, 0.0, 9.0), at(24.0, 0.0, 16.0)], thick: 3.5, ..Spec::default() }),
            ("vase, filled", Spec { form: Form::Revolve, points: vec![at(0.0, 0.0, 20.0), at(6.0, 0.0, 10.0), at(8.0, 0.0, 0.0)], fill: true, ..Spec::default() }),
            // outlines sampled together
            ("ring as a pipe", ring.clone()),
            ("ring as stacked bands", Spec { protrude: true, ..ring.clone() }),
            ("tube along a curve in no plane", Spec { form: Form::Spline, points: climbing.clone(), thick: 5.0, tube: true, ..Spec::default() }),
            ("band along a curve in no plane", Spec { form: Form::Spline, points: climbing, thick: 4.0, depth: 3, ..Spec::default() }),
            ("band along a spline", band.clone()),
            ("arch", Spec { form: Form::Arch(ArchType::Round), points: vec![at(-30.0, 0.0, 0.0), at(30.0, 0.0, 0.0)], thick: 3.0, depth: 4, simplify: 0.25, ..Spec::default() }),
            ("pyramid", Spec { form: Form::Pyramid, points: vec![at(0.0, 0.0, 0.0)], radius: 12.0, fill: true, ..Spec::default() }),
            // stones fitted together, then laid in order
            ("stepping stones on a band", Spec { stones: Some(Stones { size: 7.0, gap: 0.5, uneven: 0.6, seed: 3 }), ..band.clone() }),
            ("small stones with no gap on a disc", Spec { stones: Some(Stones { size: 4.0, gap: 0.0, uneven: 1.0, seed: 8 }), ..floor.clone() }),
            // tiles drawn together
            ("medallions", Spec { mosaic: Some(mosaic(0)), ..floor.clone() }),
            ("rug", Spec { mosaic: Some(mosaic(1)), ..floor.clone() }),
            ("planks", Spec { mosaic: Some(mosaic(2)), ..floor.clone() }),
            ("bricks", Spec { mosaic: Some(mosaic(3)), ..floor.clone() }),
            ("bricks with bevelled tops", Spec { mosaic: Some(Mosaic { bevel: true, ..mosaic(3) }), ..floor.clone() }),
            ("bevelled bricks with no mortar on a band", Spec { mosaic: Some(Mosaic { bevel: true, mortar: false, sunk: false, uneven: [0; 2], stagger: 50, ..mosaic(3) }), depth: 4, ..band }),
            ("cobblestone", Spec { mosaic: Some(mosaic(4)), ..floor.clone() }),
            // a pattern on the flat part of a form that is not flat all over, and on a form's sides
            ("rounded disc with a rug", Spec { tube: true, thick: 6.0, mosaic: Some(mosaic(1)), ..floor.clone() }),
            ("rounded disc with cobblestone", Spec { tube: true, thick: 6.0, mosaic: Some(mosaic(4)), ..floor.clone() }),
            ("solid cube", cube.clone()),
            ("hollow cube", Spec { fill: false, thick: 3.0, ..cube.clone() }),
            ("cube with bricks on its top and sides", Spec { mosaic: Some(Mosaic { bevel: true, border: 0, ..mosaic(3) }), ..cube.clone() }),
            ("hollow cube with cobblestone on its sides", Spec { fill: false, thick: 3.0, mosaic: Some(Mosaic { border: 0, ..mosaic(4) }), ..cube }),
        ]
    }

    /// Whatever differs between two builds of one form: nothing, if they
    /// are the same bricks in the same order with the same figures, to the
    /// last bit.
    fn difference(a: &Built, b: &Built) -> Option<String> {
        if a.bricks.len() != b.bricks.len() {
            return Some(format!("{} bricks against {}", a.bricks.len(), b.bricks.len()));
        }
        if let Some(k) = (0..a.bricks.len()).find(|k| a.bricks[*k] != b.bricks[*k]) {
            return Some(format!("brick {k} of {} is {:?} against {:?}", a.bricks.len(), a.bricks[k], b.bricks[k]));
        }
        if a.shades != b.shades {
            return Some("the same bricks in other colours".into());
        }
        if (a.solid.to_bits(), a.error.to_bits()) != (b.solid.to_bits(), b.error.to_bits()) {
            return Some(format!("volume {} and discrepancy {} against {} and {}", a.solid, a.error, b.solid, b.error));
        }
        ((a.grain, a.unmeasured, &a.path) != (b.grain, b.unmeasured, &b.path)).then(|| "another brick size, curve, or measured and not".into())
    }

    #[test]
    fn a_build_is_the_same_on_any_number_of_threads() {
        // A build is compared with builds saved in reports and tests, and a
        // seeded pattern has to be one pattern on every machine: so the
        // number of threads may decide how long a build takes and nothing
        // else. `forced` shares out even these small forms, which are
        // otherwise under every threshold; 3 and 7 so that the work is cut
        // where no block, row or power of two ends.
        let mut bricks = 0;
        for (name, spec) in forms_built_on_threads() {
            for measured in [true, false] {
                let one = build_with(&spec, measured, Threads::ONE).unwrap_or_else(|e| panic!("{name}: {e}"));
                bricks += one.bricks.len();
                for threads in [2, 3, 7] {
                    let several = build_with(&spec, measured, Threads::forced(threads)).unwrap_or_else(|e| panic!("{name} on {threads} threads: {e}"));
                    if let Some(differs) = difference(&one, &several) {
                        panic!("{name}, {}, on {threads} threads and on one: {differs}", if measured { "measured" } else { "unmeasured" });
                    }
                }
                // and as the editor builds it, on as many as there are, where there is work enough for them
                let usual = build_as(&spec, measured).unwrap();
                assert!(difference(&one, &usual).is_none(), "{name}: {:?}", difference(&one, &usual));
            }
        }
        // (the forms did build: a pattern that laid nothing would pass every comparison)
        assert!(bricks > 20_000, "{bricks}");
    }
}
