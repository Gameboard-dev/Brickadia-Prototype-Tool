//! The flat faces a Canvas is laid on, each its own canvas (the user,
//! 2026-11-24: "When the Canvas texture is used on a form with more than
//! one flat face, like a cube, which has 6 faces, each face gets a canvas,
//! assuming it is beyond the minimum length, width, and height. When the
//! cube depth is increased, or it is otherwise increased in size, the
//! canvas remains 2-4 microbricks indented into the face with borders at
//! the sides"; and "it could easily support a different picture per face.
//! But it would need to 'detect' how many faces there are, and update the
//! UI live whenever additional faces (flat surfaces) appear, or old faces
//! disappear or become too thin").
//!
//! A face is named by the side of the form it looks out of, the same
//! whatever the form's size, so that a face's own picture is kept while it
//! is too small to have a canvas and comes back with it (see
//! [`crate::spec::Spec::face_pictures`]).
//!
//! - A box: each of its six sides whose opening, inside a rim
//!   [`SKIN`] wide each way, is at least [`LEAST_FACE`] each way, and
//!   always the sides across its shortest length, as one window through it
//!   before: two faces where the box is deep enough for a pane each, and
//!   otherwise one pane seen from both sides ([`across`]).
//! - A filled circle, arch or spline: its two faces across its depth, each
//!   with a pane of its own where the depth has room for two, and one pane
//!   seen from both sides where it has not ([`across`]).
//!
//! The picture of each face lies [`INSET`] cells in from the face, the
//! frame standing that far proud of it, at any depth.

use super::picture::{Picture, Source};
use crate::spec::Spec;

/// A side of a form, as a viewer outside it sees it: Front looks out
/// along -Y, Back along +Y, Left along -X, Right along +X, Bottom along -Z
/// and Top along +Z.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Face {
    Front,
    Back,
    Left,
    Right,
    Top,
    Bottom,
}

impl Face {
    pub const ALL: [Face; 6] = [Face::Front, Face::Back, Face::Left, Face::Right, Face::Top, Face::Bottom];

    /// Its name, as the panel, MCP and the save say it.
    pub fn name(self) -> &'static str {
        match self {
            Face::Front => "front",
            Face::Back => "back",
            Face::Left => "left",
            Face::Right => "right",
            Face::Top => "top",
            Face::Bottom => "bottom",
        }
    }

    /// The face named `name`.
    pub fn named(name: &str) -> Option<Face> {
        Face::ALL.into_iter().find(|f| f.name() == name.trim().to_ascii_lowercase())
    }

    /// The face of a box across `axis` (0 x, 1 y, 2 z) on its low side
    /// (`side` 0) or its high one.
    pub fn of_box(axis: usize, side: usize) -> Face {
        [[Face::Left, Face::Right], [Face::Front, Face::Back], [Face::Bottom, Face::Top]][axis.min(2)][side.min(1)]
    }

    /// Whether the face, laid in `crate::spec::plane_axes` of its axis,
    /// reads mirrored from outside: so that its picture is laid mirrored
    /// and reads the right way round (the plane's two axes and the way out
    /// of the face are left-handed).
    pub fn mirrored(self) -> bool {
        matches!(self, Face::Back | Face::Left | Face::Bottom)
    }

    /// The face that names a single pane across `axis`, seen from both
    /// sides (a depth with room for one pane only, see [`panes`]): of the
    /// two, the one it reads the right way round from (front, right, top),
    /// so that a thin slab lying on the ground reads right from above.
    pub fn seen(axis: usize) -> Face {
        let low = Face::of_box(axis, 0);
        if low.mirrored() { Face::of_box(axis, 1) } else { low }
    }

    /// The axis it looks out along: 0 x, 1 y, 2 z.
    pub fn axis(self) -> usize {
        match self {
            Face::Left | Face::Right => 0,
            Face::Front | Face::Back => 1,
            Face::Bottom | Face::Top => 2,
        }
    }

    /// Which side of its axis it is on: 0 the low, 1 the high.
    pub fn side(self) -> usize {
        matches!(self, Face::Back | Face::Right | Face::Top) as usize
    }
}

/// The faces with a canvas across an axis `axis` through a depth `len`
/// (a flat form's, or a box side's opening), each with its pane's slice
/// counted from the low side: the low face and the high one, each
/// [`INSET`] in, where the depth has room for two panes, and otherwise one
/// pane named by [`Face::seen`].
pub fn across(axis: usize, len: i32) -> Vec<(Face, i32)> {
    let (front, back) = panes(len);
    if front == back { vec![(Face::seen(axis), front)] } else { vec![(Face::of_box(axis, 0), front), (Face::of_box(axis, 1), back)] }
}

/// How far in from its face a Canvas's picture lies: the frame stands
/// two cells proud of it on every face, at any depth, where the depth has
/// room (the user: "2-4 microbricks indented into the face").
pub const INSET: i32 = 2;

/// How deep a box's side with a canvas is: its picture, and the frame in
/// front of it. A side without one is a skin a cell deep.
pub const SKIN: i32 = INSET + 1;

/// The fewest cells a box's side's opening must be each way for it to
/// have a canvas of its own: below it, a picture is a few blots.
pub const LEAST_FACE: i32 = 8;

/// The slices of the front and the back pane through a depth `len`,
/// counted from the front: each [`INSET`] in from its face where the depth
/// has room, and otherwise as near as keeps the front's before the back's.
/// The same slice where the depth has room for one pane only (3 or 5
/// deep, or less), which is then seen from both sides.
pub fn panes(len: i32) -> (i32, i32) {
    (INSET.min((len - 1) / 2).max(0), (len - 1 - INSET).max(len / 2).min(len - 1).max(0))
}

/// The picture the face `face` of `spec` is drawn from: its own where the
/// Canvas has one picture a face (`Canvas::per_face`) and the face has one,
/// and the form's otherwise.
pub fn picture_of(spec: &Spec, face: Face) -> &Picture {
    let own = spec.canvas.is_some_and(|c| c.per_face);
    own.then(|| spec.face_pictures.iter().find(|(f, p)| *f == face && p.drawable().is_some()).map(|(_, p)| p)).flatten().unwrap_or(&spec.picture)
}

/// The picture source a face of `spec` is drawn from, where there is one.
pub fn source_of(spec: &Spec, face: Face) -> Option<&Source> {
    picture_of(spec, face).drawable()
}

/// The size of the face `face` of `spec`, in cells across and up, as its
/// picture is laid on it, where it has a canvas now (see
/// [`super::face_box`] for the form's largest).
pub fn size_of(spec: &Spec, face: Face) -> Option<[i32; 2]> {
    faces(spec).contains(&face).then(|| crate::glass::canvas_face_box(spec, face)).flatten()
}

/// The faces of `spec` that have a canvas now, in the order of
/// [`Face::ALL`]: none for a form not laid as a Canvas.
pub fn faces(spec: &Spec) -> Vec<Face> {
    if !super::laid(spec) {
        return Vec::new();
    }
    let mut out = crate::glass::canvas_faces(spec);
    out.sort();
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn panes_are_inset_where_there_is_room_and_shared_where_there_is_not() {
        assert_eq!(panes(1), (0, 0));
        assert_eq!(panes(3), (1, 1));
        assert_eq!(panes(4), (1, 2));
        assert_eq!(panes(5), (2, 2));
        assert_eq!(panes(6), (2, 3));
        assert_eq!(panes(40), (2, 37));
        for f in Face::ALL {
            assert_eq!(Face::named(f.name()), Some(f));
        }
    }
}
