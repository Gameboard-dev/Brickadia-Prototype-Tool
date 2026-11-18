//! Why a form could not be built.
//!
//! Automatic brick size chooses its next size by why the last one was
//! refused: a plant refused as too large is tried in larger bricks, and so
//! is a maze or an arch refused as too much hedge. It did that by looking
//! for "too large" and "too much hedge" in the message, so a message
//! reworded where it was made would have changed the brick size a maze is
//! built at, with no error anywhere. Those failures are variants here,
//! carrying their numbers and no prose, and the one `Display` below words
//! them; so are the others a caller or a test tells apart.
//!
//! What no caller tells apart (a curve whose points are in a line, a maze
//! whose rings are too close, a piece of furniture too large for its
//! bricks) is [`BuildError::Refused`], in the words of the code that found
//! it, which knows what to advise. Giving each of those a variant would be
//! some twenty variants that nothing matches on.
//!
//! [`crate::spec::build`] returns a `String`, as the editor expects: the
//! error becomes its `Display` there (`impl From<BuildError> for String`).
//! [`crate::spec::try_build`] returns this enum.

use crate::mesh::MeshError;
use std::fmt;

#[derive(Clone, Debug, PartialEq)]
pub enum BuildError {
    /// A thickness, depth, radius or longest brick that is not above 0.
    NotPositive,
    /// A point that is infinite or not a number.
    NotANumber,
    /// Something further across than [`crate::spec::MAX_SPAN`].
    TooFar { most: f64 },
    /// More cells than may be built ([`crate::spec::MAX_CELLS`]).
    TooLarge { cells: i64, most: i64 },
    /// More hedge than may be built: `long` microbricks of it, `thick`
    /// thick and `deep` deep (a maze's walls are as deep as they are tall).
    TooMuchHedge { maze: bool, long: f64, thick: f64, deep: f64, most: f64 },
    /// Fewer points than the form needs.
    NeedsPoints { needs: usize, has: usize },
    /// The mesh of an imported form.
    Mesh(MeshError),
    /// Anything else that cannot be built, in the words of the code that
    /// found it.
    Refused(String),
}

impl fmt::Display for BuildError {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        match self {
            BuildError::NotPositive => write!(f, "thickness, depth and radius must all be positive"),
            BuildError::NotANumber => write!(f, "a point is not a number"),
            BuildError::TooFar { most } => write!(f, "the form is too large to build: nothing may be more than {most} microbricks across; bring its points closer together"),
            BuildError::TooLarge { cells, most } => write!(f, "the form is too large to build: it spans {cells} cells and the limit is {most}; make it smaller"),
            BuildError::TooMuchHedge { maze: true, long, thick, deep, most } => write!(f, "the maze is too much hedge to build: {long:.0} microbricks of wall, {thick} thick and {deep} tall, is {:.0} cubic microbricks of hedge, and the limit is {most}; give it fewer rings, or make it smaller, or its walls thinner or lower", long * thick * deep),
            BuildError::TooMuchHedge { maze: false, long, thick, deep, most } => write!(f, "the form is too much hedge to build: {long:.0} microbricks of it, {thick} thick and {deep} deep, is {:.0} cubic microbricks of hedge, and the limit is {most}; make it smaller, thinner or less deep", long * thick * deep),
            BuildError::NeedsPoints { needs, has } => write!(f, "this form needs {needs} point{}, and has {has}", if *needs == 1 { "" } else { "s" }),
            BuildError::Mesh(e) => write!(f, "{e}"),
            BuildError::Refused(why) => write!(f, "{why}"),
        }
    }
}

impl std::error::Error for BuildError {}

impl From<BuildError> for String {
    fn from(e: BuildError) -> String {
        e.to_string()
    }
}

/// A refusal worded where it was found (see [`BuildError::Refused`]).
impl From<String> for BuildError {
    fn from(why: String) -> BuildError {
        BuildError::Refused(why)
    }
}

impl From<&str> for BuildError {
    fn from(why: &str) -> BuildError {
        BuildError::Refused(why.to_string())
    }
}

impl From<MeshError> for BuildError {
    fn from(e: MeshError) -> BuildError {
        BuildError::Mesh(e)
    }
}
