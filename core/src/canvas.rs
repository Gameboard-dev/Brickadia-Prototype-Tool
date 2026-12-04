//! The Canvas: a picture laid on a form's flat faces in bricks, a cell a
//! microbrick, each cell the mean colour of the picture it covers.
//!
//! The user, 2026-11-23: "I feel like what we've made for picture to
//! stained glass narrows its use case down inappropriately. It is an image
//! to bricks converter, so it belongs in a different place. A 'Canvas'
//! form - the one we discussed." The one discussed (2026-11-22): "A
//! pattern style Canvas that lays the pattern on flat faces only", where
//! "Canvas only makes sense on the flat sides of the Cube, the filled Arch
//! and the Circle. The Texture shouldn't appear on curved forms like the
//! Sphere." And: "The transparency of the canvas can then be adjusted from
//! opaque to fully transparent."
//!
//! ## Where it sits
//!
//! The Canvas is one of the Texture list's choices (the panel's
//! `texture`), beside the mosaic's styles, stepping stones, hedge and
//! glass: the list is where a form is given one way of laying its faces,
//! and a form has one. It is a setting of its own on the form
//! ([`Canvas`], `Spec::canvas`), with the picture beside it
//! (`Spec::picture`, see [`picture`]), and not a kind of glass, so that a
//! picture is any form's bricks first and glass only when Transparency
//! asks: at 0 its bricks are plain bricks of the picture's colours, and
//! from 1 to 10 the game's glass ([`alpha`]). A picture in glass, which
//! stained glass's Pictorial family drew, is the Canvas made see-through.
//!
//! It is laid by the same layout glass has for a flat face ([`glazed`]):
//! the box's sides, the filled arch's and the circle's faces and a filled
//! spline's outline, each inside a frame, through the form's depth held to
//! three, as a window's is. Each face with room has a canvas of its own
//! ([`faces`]), a pane a single slice deep set [`faces::INSET`] in from the
//! face, cuts and all, so the face is flush whatever the depth. That layout
//! already finds every flat face these forms have, cuts the picture on the
//! slant, and joins each colour's cells into the fewest bricks, so a second
//! layout for plain brick would be the same code again. The picture is
//! converted by [`picture::paint`] in the Canvas's [`Style`]: Pixels, square
//! blocks each the area mean of the picture in linear light ([`pixels`]),
//! their size set by Detail; or Geometrize, the picture fitted with
//! flat-colour shapes ([`geometrize`]) and its patches laid on the cells and
//! cut on the slant by the Cathedral's rule ([`patches`]).

use crate::spec::{Form, Spec};

mod settings;
pub use settings::{Canvas, CanvasTable, Shapes, Style, SHAPES, STYLES};
pub mod faces;
pub mod geometrize;
pub mod patches;
pub mod picture;
pub mod pixels;

/// The colour of a Canvas with no picture yet: a primed canvas's
/// off-white, so that the face shows where the picture will go.
pub const BLANK: [u8; 3] = [236, 232, 222];

/// Whether a form may be given a Canvas: the forms with a flat face, the
/// Cube's sides, the filled Arch, the Circle and a filled spline's outline
/// (which glass already treats as a window); never the Sphere, whose
/// faces are curved.
pub fn offered(form: Form) -> bool {
    matches!(form, Form::Arch(_) | Form::Cube | Form::Circle | Form::Spline | Form::Bezier)
}

/// Whether a form is laid as a Canvas: it has one, and a flat face for it
/// as it stands (a box, or a filled arch, circle or spline that is not a
/// round tube or a hedge). See [`settle`] for a form that has none.
pub fn laid(spec: &Spec) -> bool {
    spec.canvas.is_some()
        && offered(spec.form)
        && match spec.form {
            Form::Cube => spec.pulls.is_empty(),
            _ => spec.fill && !spec.tube && !spec.hedged(),
        }
}

/// The glass a Canvas is laid as: stained, its face drawn from the picture
/// (see `glass::forms::Tinted`), a frame a microbrick wide, and the
/// Canvas's Transparency. Nothing but the layout reads it.
pub fn glass(canvas: Canvas) -> crate::glass::Glass {
    use crate::glass::{Glass, Kind, Subject};
    Glass { kind: Kind::Stained, subject: Subject::Geometric, lead: 1, border: 0, transparency: canvas.transparency, ..Glass::DEFAULT }
}

/// `spec` as the build lays it, where it is laid as a Canvas: glazed with
/// the Canvas's [`glass`], which the layout of glass then lays (see the
/// module's notes). `None` for any other form.
pub fn glazed(spec: &Spec) -> Option<Spec> {
    let canvas = spec.canvas.filter(|_| laid(spec))?;
    Some(Spec { glass: Some(glass(canvas)), ..spec.clone() })
}

/// The alpha a Canvas's picture is coloured in at Transparency
/// `transparency`: opaque at 0, so that its bricks are plain bricks, and
/// the game's step of glass of that number from 1 to 10. Only where a
/// brick is coloured, and never in the build: a change of it builds
/// nothing.
pub fn alpha(transparency: i32) -> u8 {
    if transparency <= 0 { 255 } else { crate::glass::alpha_clear(transparency) }
}

/// Set a Canvas that has no flat face to what is built, and say why, in
/// the three parts the user asked of a note (2026-11-19 and 2026-11-23):
/// the issue, what it means, and the control and value to set. A ring is
/// filled, as glass fills one; any other form without a face (an unfilled
/// arch or spline, a round tube, a hedge) has its Canvas taken off, its
/// picture kept on the form for the Canvas chosen again. `None` where
/// nothing was set.
pub fn settle(spec: &mut Spec) -> Option<String> {
    if spec.canvas.is_none() || !offered(spec.form) || laid(spec) {
        return None;
    }
    if spec.form == Form::Circle && !spec.fill && !spec.tube {
        spec.fill = true;
        return Some("A ring has no flat face for a Canvas: the picture is laid on a filled circle. Fill is ticked; for a ring, set Texture to none first.".into());
    }
    spec.canvas = None;
    let why = if spec.tube { "a round tube is curved all round" } else if spec.hedged() { "a hedge is grown, not laid" } else { "a band curves along its length" };
    Some(format!("A Canvas needs a flat face, and {why}, so it is built without one: Texture is set to none. Tick Fill (and untick Round tube), then choose Canvas again; the picture is kept."))
}

/// The box of a Canvas's flat face, in cells across and up, as its picture
/// is laid on it (see [`picture::view`]); `None` for a form not laid as a
/// Canvas. A box's is its face with the most room.
pub fn face_box(spec: &Spec) -> Option<[i32; 2]> {
    crate::glass::face_box(&glazed(spec)?)
}

/// The least size across a Canvas's face keeps all of its picture's shapes
/// at (see [`picture::least_across`]), at the face's own proportions,
/// where it is known; `None` where it has no picture or no flat face, or
/// while it is being found on a thread of its own
/// ([`picture::least_behind`]), so that asking never holds up a build.
pub fn picture_needs(spec: &Spec) -> Option<i32> {
    picture::least_behind(spec.picture.source.as_ref().filter(|s| s.drawable())?, face_box(spec)?)
}

/// What a Canvas smaller than its picture keeps all its shapes at says,
/// in the three parts the user asked of a note (2026-11-19 and
/// 2026-11-23): the issue, what it means, and the control and value that
/// give the full picture. `None` where the face is that large, has no
/// picture, or the size is still being found (see [`picture_needs`]).
/// Nothing is set: the face is drawn from its picture all the same,
/// coarser.
pub fn picture_notice(spec: &Spec) -> Option<String> {
    let glazed = glazed(spec)?;
    let across = crate::glass::across(&glazed, None)?;
    let need = picture_needs(spec)?;
    if across >= need {
        return None;
    }
    let set = crate::glass::grown_to(&glazed, need, |x| x >= need).unwrap_or_else(|| "Make the form larger".to_string());
    let what = if spec.form == Form::Cube { "This box's largest face" } else { "This face" };
    Some(format!("{what} is {across} across; the picture keeps all its shapes from {need} across, so finer shapes and lines merge. {set} for the full picture."))
}

/// The outline of a Canvas's face, as the generator is asked to fill it
/// (see [`picture::full_prompt`]).
pub fn picture_shape(spec: &Spec) -> picture::Shape {
    match spec.form {
        Form::Circle => picture::Shape::Round,
        Form::Arch(_) => picture::Shape::Arched,
        _ => picture::Shape::Rectangular,
    }
}

/// How a Canvas's picture lies on its face (see [`picture::view`]), for
/// the panel and MCP to say what it needs: `None` for a form with no
/// Canvas or no picture yet.
pub fn picture_view(spec: &Spec) -> Option<picture::View> {
    Some(picture::view(spec.picture.drawable()?, face_box(spec)?))
}

#[cfg(test)]
mod tests;
