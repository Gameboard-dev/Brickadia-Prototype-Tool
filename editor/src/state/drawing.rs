//! A joined form's bricks coloured and sorted into tiles on its join's
//! own thread, so that the window's thread only compares tiles (waves39).
//!
//! Each wave of a landscape's plants cuts its lawn, so the join that
//! comes after it gives the lawn new bricks, and the frame that took the
//! join coloured the lawn's 1.4 million pieces (50 to 130 ms), sorted the
//! solid from those seen through (30 to 180), sorted them into tiles and
//! compared those (30 to 120), and copied each tile changed to be handed
//! over (10 to 70): one frame of 150 to 650 ms a wave on the 1000 by 800
//! Mediterranean (plants34; docs/performance.md, "The frames while the
//! plants arrive"). The same work is done here on the join's thread for
//! each form whose pieces changed, and the frame takes the tiles it made
//! ([`crate::tiles::Tiles::adopt`]), comparing each tile and copying none.
//!
//! What a form's bricks are coloured by beyond its pieces is in
//! [`DrawnBy`]: its paint and box, its water, and how it is dimmed (the
//! forms not being edited are drawn darker; see `lib.rs`). A drawing is
//! used only while those are what the view would colour the form by now;
//! a form picked since, or recoloured, is coloured by the window's thread
//! as before until its next join. The bricks are those the window's
//! thread would have made, in the same order (see `drawn_like_the_window`
//! in `state/tests/joins.rs`).

use super::*;
use crate::paint::Rgba;
use crate::tiles::{Drawn, Sorted};

/// What a form's bricks are coloured by besides its pieces: its paint and
/// its box, its pond's water (see [`State::waters`]), how it is dimmed
/// (`None` for the form being edited, drawn in its own colours, and for
/// another form whether it is picked: see [`drawn_colour`]), and its
/// glass. A change of the glass's colours alone colours the same bricks
/// otherwise (`State::recolour`), and the join, which goes by the bricks,
/// is kept (see `State::pieces`): without the glass here, its drawing was
/// kept with it, in the old colours. So with its panes' alpha
/// ([`super::painting::pane_alpha`]): a Canvas joined to another form and
/// made see-through kept its drawing in the old alpha until it was next
/// joined.
#[derive(Clone, PartialEq, Debug)]
pub(crate) struct DrawnBy {
    pub(crate) paint: Paint,
    pub(crate) bounds: Option<Bounds>,
    pub(crate) water: Option<(Rgba, u8)>,
    pub(crate) dim: Option<bool>,
    pub(crate) glass: Option<brickloft_core::glass::Glass>,
    pub(crate) panes: Option<u8>,
}

/// One form's share of a join as the view draws it: its solid bricks by
/// tile, and its bricks seen through, each with its colour, which the
/// view lays with the water's (see `lib.rs`).
///
/// The bricks seen through are shared with the form's last drawing where
/// they are the same: a lawn's water stays as it was while each wave of
/// plants cuts its ground, and the view, given the same list again, does
/// not lay the water afresh (20 to 60 ms a wave on the window's thread).
#[derive(Debug)]
pub struct Drawing {
    pub(crate) by: DrawnBy,
    pub solid: Sorted,
    pub seen: Arc<Vec<(CellBrick, Option<Rgba>)>>,
}

/// How a solid brick of `colour` is drawn: in its colour, or the neutral
/// one where it has none (left to the player's colour in the game), and
/// for a form not being edited (`dim` some) a little darker, to tell the
/// forms apart: less so for one picked with the form being edited, to be
/// copied.
pub(crate) fn drawn_colour(colour: Option<Rgba>, dim: Option<bool>) -> [u8; 3] {
    let [r, g, b, _] = colour.unwrap_or(crate::paint::UNPAINTED);
    match dim {
        None => [r, g, b],
        Some(picked) => {
            let dim = if picked { 0.9 } else { 0.72 };
            let shade = |c: u8| (c as f32 * dim) as u8;
            [shade(r), shade(g), shade(b)]
        }
    }
}

/// `brick` of `form`, coloured `colour`, as it is drawn: a brick of a
/// blend or stripes cut where the colour changes along it (see
/// `Paint::cut_along`), each piece its own colour; any other whole. `from`
/// is the brick of the form's build it is, if it is one whole.
pub(super) fn cut(form: Shown, brick: &CellBrick, from: Option<usize>, colour: Option<Rgba>, mut put: impl FnMut(CellBrick, Option<Rgba>)) {
    let (built, paint, bounds, _, spec) = form;
    let patterned = paint.mode == crate::paint::Mode::Pattern && built.shades.len() == built.bricks.len();
    if patterned || !matches!(paint.mode, crate::paint::Mode::Blend | crate::paint::Mode::Stripes) {
        return put(*brick, colour);
    }
    let (lo, hi) = bounds.unwrap_or(([0; 3], [1; 3]));
    let (axis, back) = grows_along(spec).unwrap_or((paint.axis.min(2), false));
    // (where it was joined from ramps that run on, if it is that brick whole)
    let seams = from.filter(|&n| built.bricks.get(n) == Some(brick)).map(|n| built.seams_of(n)).unwrap_or_default();
    // (a glazed form's panes in its Transparency's alpha, as `colour_of` gives a brick whole)
    let (alpha, shade) = (super::painting::pane_alpha(spec), from.and_then(|n| built.shades.get(n).copied()));
    for (piece, colour) in paint.cut_along(brick, lo, hi, axis, back, &seams) {
        put(piece, super::painting::glazed(alpha, shade, colour));
    }
}

/// Each brick of `part`, a form's share of a join, with its colour and
/// the brick of its form's build it came from (none for what is left of
/// the cut bricks), in the order [`State::painted`] gives them: the
/// pieces, then what is left of the cut bricks, joined up (as the join's
/// thread did, if by this paint).
pub(super) fn each_coloured(form: Shown, part: &Part, mut put: impl FnMut(CellBrick, Option<Rgba>, Option<usize>)) {
    for piece in part.pieces.iter().filter(|piece| !piece.loose) {
        cut(form, &piece.brick, piece.from, colour_of(form, piece.from, &piece.brick), |brick, colour| put(brick, colour, piece.from));
    }
    match part.loose.as_ref().filter(|((paint, bounds, glass, panes), _)| paint == form.1 && *bounds == form.2 && *glass == form.4.glass && *panes == super::painting::pane_alpha(form.4)) {
        Some((_, done)) => done.iter().for_each(|(cell, colour)| put(*cell, *colour, None)),
        None => loose_joined(form, part.pieces.iter()).into_iter().for_each(|(cell, colour)| put(cell, colour, None)),
    }
}

/// `part` of `form` coloured by `by` and its solid bricks sorted into tiles
/// of the side its last drawing's had, `last` (if it has one), whose
/// bricks seen through it keeps where they are the same.
pub(super) fn draw(form: Shown, part: &Part, by: DrawnBy, last: Option<&Drawing>) -> Drawing {
    let mut solid: Vec<Drawn> = Vec::with_capacity(part.pieces.len());
    let mut seen = Vec::new();
    each_coloured(form, part, |brick, colour, _| match seen_through(&[by.water], colour, 0) {
        Some(_) => seen.push((brick, colour)),
        None => solid.push((brick, drawn_colour(colour, by.dim), [false; 3])),
    });
    let seen = match last.filter(|last| *last.seen == seen) {
        Some(last) => last.seen.clone(),
        None => Arc::new(seen),
    };
    Drawing { solid: crate::tiles::sorted(solid.iter().copied(), last.map_or(0, |last| last.solid.side)), seen, by }
}

impl State {
    /// What form `n` (0 the one being edited, then the others) is coloured
    /// by now, besides its pieces (see [`DrawnBy`]): `waters` and `picked`
    /// are [`State::waters`] and [`State::picked`].
    pub(super) fn drawn_by(form: Shown, n: usize, waters: &[Option<(Rgba, u8)>], picked: &[bool]) -> DrawnBy {
        DrawnBy { paint: form.1.clone(), bounds: form.2, water: waters.get(n).copied().flatten(), dim: (n > 0).then(|| picked.get(n).copied().unwrap_or(false)), glass: form.4.glass, panes: super::painting::pane_alpha(form.4) }
    }
}

/// A fitted form of a join as its thread is given it: what it is coloured
/// by now, and its share of the last join, where it was the same form
/// there (see [`drawn`]). Only for the join on a thread of its own (not in a browser).
#[cfg(not(target_arch = "wasm32"))]
pub(super) type Colouring = (DrawnBy, Option<Arc<Part>>);

/// `part`, the share of `member` in a join, drawn as `colouring` says: the
/// drawing of its share of the last join where that is the same pieces
/// coloured the same way (a plant on a lawn, when the plants that arrive
/// cut the lawn and not it), and made afresh otherwise, in tiles of the
/// side its last ones had.
#[cfg(not(target_arch = "wasm32"))]
pub(super) fn drawn(part: &Part, member: &Member, colouring: &Colouring) -> Arc<Drawing> {
    let (by, before) = colouring;
    let last = before.as_ref().and_then(|before| before.drawing.as_ref().map(|drawing| (before, drawing)));
    // (by the bricks and what each came from, not which member: a plant's share drawn apart on its build's thread is member 0, see `Part::drawn_apart`)
    let same = |a: &Piece, b: &Piece| a.brick == b.brick && a.from == b.from && a.loose == b.loose;
    if let Some((_, drawing)) = last.filter(|(before, drawing)| drawing.by == *by && before.print == part.print && before.pieces.len() == part.pieces.len() && before.pieces.iter().zip(&part.pieces).all(|(a, b)| same(a, b))) {
        return drawing.clone();
    }
    let form = (member.built, &by.paint, by.bounds, member.place, member.spec);
    Arc::new(draw(form, part, by.clone(), last.map(|(_, drawing)| &**drawing)))
}
