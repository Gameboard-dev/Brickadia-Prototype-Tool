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
    /// More cells than may be built ([`crate::spec::Spec::most_cells`]).
    TooLarge { cells: i64, most: i64 },
    /// Within the most cells allowed, but more memory than the computer
    /// would give: `bytes` for `cells` cells. Asked before the work
    /// begins, where the limit has been raised past the usual one (see
    /// `spec::check_size`), so that a limit set high says so and does not
    /// stop the program when it runs out part of the way through.
    OutOfMemory { cells: i64, bytes: u64 },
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
            BuildError::TooLarge { cells, most } => write!(f, "the form is too large to build: it would need {} cells at its brick size, and the most allowed is {}; make it smaller, or its bricks larger", grouped(*cells), grouped(*most)),
            BuildError::OutOfMemory { cells, bytes } => write!(f, "the computer could not give the {} MB that the form's {} cells need; make it smaller, or its bricks larger", grouped(bytes.div_ceil(1_000_000) as i64), grouped(*cells)),
            BuildError::TooMuchHedge { maze: true, long, thick, deep, most } => write!(f, "the maze is too much hedge to build: {long:.0} microbricks of wall, {thick} thick and {deep} tall, is {:.0} cubic microbricks of hedge, and the limit is {most}; give it fewer rings, or make it smaller, or its walls thinner or lower", long * thick * deep),
            BuildError::TooMuchHedge { maze: false, long, thick, deep, most } => write!(f, "the form is too much hedge to build: {long:.0} microbricks of it, {thick} thick and {deep} deep, is {:.0} cubic microbricks of hedge, and the limit is {most}; make it smaller, thinner or less deep", long * thick * deep),
            BuildError::NeedsPoints { needs, has } => write!(f, "this form needs {needs} point{}, and has {has}", if *needs == 1 { "" } else { "s" }),
            BuildError::Mesh(e) => write!(f, "{e}"),
            BuildError::Refused(why) => write!(f, "{why}"),
        }
    }
}

impl std::error::Error for BuildError {}

/// A whole number with its thousands marked, "41,000,000": a count of
/// cells is eight digits or more, and unmarked it has to be counted off by
/// eye to be read (the user's example, 2026-11-19, wrote it so).
pub fn grouped(n: i64) -> String {
    let digits = n.unsigned_abs().to_string();
    let mut out = String::with_capacity(digits.len() + digits.len() / 3 + 1);
    if n < 0 {
        out.push('-');
    }
    for (k, c) in digits.chars().enumerate() {
        if k > 0 && (digits.len() - k) % 3 == 0 {
            out.push(',');
        }
        out.push(c);
    }
    out
}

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
