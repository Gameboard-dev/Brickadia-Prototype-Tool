//! Everything that can go wrong reading a form from its save text, in one
//! place, as [`crate::mesh::MeshError`] is for a mesh.
//!
//! The reader was written with a `String` made where each failure was
//! found: 32 of them with 28 wordings, two passed on from other readers,
//! and lists of words and fields typed out by hand beside the tables they
//! repeat. Here a variant carries what failed and no prose, the one
//! `Display` below words it, and the lists in a message come from the same
//! tables the reader reads by (the kinds, the styles, and the field names
//! of [`super::fields`]), so a message cannot fall out of step with them.
//!
//! A save of another format version never reaches the reader (the editor
//! refuses it whole), so a form word that is gone is unknown like any
//! other. A setting removed within this version is not: every form saved
//! before it went carries its line, and "unknown key" would leave the
//! reader wondering what is wrong with their save. Those are
//! [`ReadError::Removed`], named from [`REMOVED`].
//!
//! Where a caller wants a `String` (the editor's save and MCP routes), the
//! error becomes its `Display` at that boundary (`impl From<ReadError> for
//! String`).

use crate::mesh::MeshError;
use std::fmt;

/// What a value should have been, where it was not.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Value {
    /// a number, `inf` or `-inf`
    Number,
    /// a whole number; in a comma setting, a choice of 1 or 0 is one too
    Whole,
    /// `true` or `false`
    Flag,
    /// a whole number from 0 up
    Seed,
}

#[derive(Clone, Debug, PartialEq)]
pub enum ReadError {
    /// A line that is not `key = value`.
    NotKeyValue { line: usize, text: String },
    /// A key that is no setting of a form.
    UnknownKey { line: usize, key: String },
    /// A setting that was removed: `removed` is its index in [`REMOVED`].
    /// Refused like an unknown key and not passed over, by the user's
    /// decision (2026-11-21): a save is read as written or not at all.
    Removed { line: usize, removed: usize },
    /// A word that is not one of those `field` of `setting` may be: a form,
    /// an arch type, a kind, a style. `words` are those it may be.
    UnknownWord { line: usize, setting: &'static str, field: &'static str, word: String, words: Vec<&'static str> },
    /// Text where a value of some kind should be.
    NotA { line: usize, setting: &'static str, field: &'static str, what: Value, text: String },
    /// The wrong number of values: `fields` names each in order, the
    /// first `least` must be given and the rest may be left out, and
    /// `none` says whether the setting may be `none` instead.
    WrongCount { line: usize, setting: &'static str, fields: Vec<&'static str>, least: usize, none: bool },
    /// An added point not written as where it takes hold, `>`, and how far it moves.
    NotAPull { line: usize, text: String },
    /// Added points on a form that is not grass. Only grass has them, as
    /// the touches of a brush on its ground: they were removed from every
    /// other form, which they pulled out of shape, because they gave bad
    /// results there.
    PullsOffGrass { line: usize },
    /// A number outside what it may be.
    OutOfRange { line: usize, setting: &'static str, field: &'static str, text: String, low: f64, high: f64 },
    /// A whole number within its range that is not one of the few it may
    /// be: a dome's corners per window, which are 3, 5, 6 or 8 and not 4 or
    /// 7 (see [`crate::glass::CORNERS`]). Refused and not moved to a
    /// neighbour, since either neighbour is a different tiling from the
    /// one the save asked for.
    NotOneOf { line: usize, setting: &'static str, field: &'static str, text: String, values: &'static [i32] },
    /// The `import` setting's mesh name, which only [`MeshError`] words.
    Mesh { line: usize, error: MeshError },
    /// More points or touches than a form may have (see
    /// [`crate::spec::MOST_POINTS`] and [`crate::spec::MOST_TOUCHES`]):
    /// found once every line is read.
    TooMany { what: &'static str, found: usize, most: usize },
    /// A Bricks form's `bricks` line that cannot be read: `why` says which
    /// brick and what is wrong with it (see `crate::bricks::read`).
    Bricks { line: usize, why: String },
    /// A stained form's picture that cannot be read (see `glass::pictorial::line`).
    Picture { line: usize },
}

impl ReadError {
    /// The line of the text it was found on, counting from 1; `None` for
    /// what is found of the form as a whole.
    pub fn line(&self) -> Option<usize> {
        match self {
            ReadError::NotKeyValue { line, .. }
            | ReadError::UnknownKey { line, .. }
            | ReadError::Removed { line, .. }
            | ReadError::UnknownWord { line, .. }
            | ReadError::NotA { line, .. }
            | ReadError::WrongCount { line, .. }
            | ReadError::NotAPull { line, .. }
            | ReadError::PullsOffGrass { line }
            | ReadError::OutOfRange { line, .. }
            | ReadError::NotOneOf { line, .. }
            | ReadError::Mesh { line, .. }
            | ReadError::Bricks { line, .. }
            | ReadError::Picture { line } => Some(*line),
            ReadError::TooMany { .. } => None,
        }
    }
}

/// The settings removed from the save format within its version 3, by
/// their key in a save: the control each was in the editor, and what is
/// done instead.
pub const REMOVED: [(&str, &str, &str); 5] = [
    ("grain", "Brick size", "every form is built at 1 microbrick, and at a larger size only when it is too large"),
    ("budget", "Brick budget", "every form is fitted as closely as its bricks can follow it"),
    ("simplify", "Simplify", "every form is fitted as closely as its bricks can follow it"),
    ("wedges", "Use ramps and corner pieces", "every form is built with ramps and corner pieces"),
    ("max_ext", "Longest brick", "every brick may be as long as the game allows, 4000 microbricks"),
];

/// What is said of the removed setting `key`: the MCP tools' answer when a
/// call asks for one, and the start of the reader's message.
pub fn removed(key: &str) -> Option<String> {
    let (key, label, instead) = REMOVED.iter().find(|r| r.0 == key)?;
    Some(format!("`{key}` is the {label} setting, which no longer exists: {instead}"))
}

/// `a`, `a or b`, `a, b or c`, each in backticks.
fn either(words: &[&str]) -> String {
    let quoted: Vec<String> = words.iter().map(|w| format!("`{w}`")).collect();
    match quoted.split_last() {
        Some((last, [])) => last.clone(),
        Some((last, rest)) => format!("{} or {last}", rest.join(", ")),
        None => String::new(),
    }
}

impl fmt::Display for ReadError {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        if let Some(line) = self.line() {
            write!(f, "line {line}: ")?;
        }
        // which value: a setting's own name where it has one value, and its field's after it where it has several
        let place = |setting: &str, field: &str| if field.is_empty() || field == setting { setting.to_string() } else { format!("{setting}, its {field}") };
        match self {
            ReadError::NotKeyValue { text, .. } => write!(f, "expected `key = value`, not `{text}`"),
            ReadError::Bricks { why, .. } => write!(f, "bricks: {why}"),
            ReadError::Picture { .. } => write!(f, "picture: not a picture as a save writes one (made or file, a seed, four sizes and the image in base64)"),
            ReadError::UnknownKey { key, .. } => write!(f, "unknown key `{key}`: no form has such a setting"),
            // (a save is the one text that carries a removed setting unasked, so the reader says where it came from)
            ReadError::Removed { removed: at, .. } => write!(f, "{}. It was saved by an earlier version of Brickloft, which this one does not open", removed(REMOVED[*at].0).unwrap_or_default()),
            ReadError::UnknownWord { setting, field, word, words, .. } => {
                let what = if field == setting { field.to_string() } else { format!("{field} in `{setting}`") };
                write!(f, "unknown {what} `{word}`: it is one of {}", either(words))
            }
            ReadError::NotA { setting, field, what, text, .. } => {
                let what = match what {
                    Value::Number => "a number",
                    Value::Whole => "a whole number",
                    Value::Flag => "true or false",
                    Value::Seed => "a seed, a whole number from 0 up",
                };
                write!(f, "{} is `{text}`, which is not {what}", place(setting, field))
            }
            ReadError::WrongCount { setting, fields, least, none, .. } => {
                write!(f, "{setting}: expected `{}`", fields.join(","))?;
                if *least < fields.len() {
                    if *least <= 1 { write!(f, ", or the first few of them")? } else { write!(f, ", or the first {least} or more of them")? }
                }
                if *none {
                    write!(f, ", or `none`")?;
                }
                Ok(())
            }
            ReadError::NotAPull { text, .. } => write!(f, "pulls: expected a point, then >, then how far it moves, not `{text}`"),
            ReadError::PullsOffGrass { .. } => write!(f, "pulls: only a landscape takes added points, as the touches of its brush; no other form has them any more"),
            ReadError::OutOfRange { setting, field, text, low, high, .. } => write!(f, "{} is `{text}`, and it is from {low} to {high}", place(setting, field)),
            ReadError::NotOneOf { setting, field, text, values, .. } => {
                let values: Vec<String> = values.iter().map(|v| v.to_string()).collect();
                write!(f, "{} is `{text}`, and it is one of {}", place(setting, field), either(&values.iter().map(String::as_str).collect::<Vec<_>>()))
            }
            ReadError::Mesh { error, .. } => write!(f, "import: {error}"),
            ReadError::TooMany { what, found, most } => write!(f, "a form takes at most {most} {what}, and this one has {found}"),
        }
    }
}

impl std::error::Error for ReadError {}

impl From<ReadError> for String {
    fn from(e: ReadError) -> String {
        e.to_string()
    }
}
