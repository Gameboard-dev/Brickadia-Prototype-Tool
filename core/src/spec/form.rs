//! What each form is: [`Form`], the forms of the menu ([`FORMS`]),
//! how a form is sized ([`Sizing`]) and its facts ([`FormFacts`])
//! (moved out of `spec.rs` by concern, 2026-11-20).

use super::*;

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

/// How a form's brick size is chosen (see `build_upright`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Sizing {
    /// Single microbricks, whatever the form's size: furniture. Its
    /// boards are a whole number of cells thick and it is exact as it
    /// stands, so a coarser lattice has nothing to save: shrunk and scaled
    /// back up, a board 2 thick on bricks of 3 would be 3 thick or gone,
    /// which is another piece of furniture and not a rougher fit of this
    /// one. Fewer bricks come from fewer books.
    Always1,
    /// Single microbricks: a maze. Its walls are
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
    /// plant. But a plant too large for single
    /// microbricks, refused, stopped growing: past some height the slider
    /// moved and the plant did not. A plant that large has parts thick
    /// enough to come through at the coarser size.
    FinestAllowed,
    /// As a plant, the finest size that is not refused as too large, but
    /// held to `Spec::coarsest_grain`, past which the form would no longer
    /// be built: every other form.
    FinestThatFits,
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
            Form::Arc => ("arc", 3, FinestThatFits, true),
            Form::Circle => ("circle", 1, FinestThatFits, true),
            Form::Arch(_) => ("arch", 2, FinestThatFits, true),
            Form::Spline => ("spline", 2, FinestThatFits, true),
            // (Spline's Bézier mode, saved under its word: see `Form::Bezier`)
            Form::Bezier => ("spline", 2, FinestThatFits, true),
            Form::Sphere => ("sphere", 1, FinestThatFits, false),
            Form::Revolve => ("revolve", 2, FinestThatFits, false),
            Form::Pyramid => ("pyramid", 1, FinestThatFits, false),
            // (flat as it always was: its brick size divides its `depth`, which a cube does
            // not read. A solid cube is one brick at any size, so this changes nothing for
            // one; for a hollow one it may hold the size down. Left for a measurement.)
            Form::Cube => ("cube", 1, FinestThatFits, true),
            // (a bush or a flower is a tree of another kind)
            Form::Tree => ("tree", 1, FinestAllowed, false),
            // (laid out cell by cell and its bricks exactly, as when it was a plant)
            Form::Landscape => ("landscape", 1, FinestAllowed, false),
            Form::Furniture => ("furniture", 1, Always1, false),
            Form::Maze => ("maze", 1, Finest, false),
            Form::Imported => ("imported", 1, FinestThatFits, false),
            // (single microbricks when the size is automatic, as a maze: a
            // pillar's mouldings and flutes are a cell or two, and coarser
            // they are another pillar, not a rougher fit of this one)
            Form::Pillar => ("pillar", 1, Finest, false),
            Form::Bricks => ("bricks", 1, Always1, false),
        };
        FormFacts { word, points, sizing, flat }
    }
}
