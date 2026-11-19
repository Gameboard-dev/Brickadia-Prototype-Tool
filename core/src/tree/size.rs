//! The Size control: a whole plant made larger or smaller at once.
//!
//! The user's decision (2026-11-19): "Size scales everything, keep Width
//! and Height. The other settings are updated in sync with this one." So
//! Size is no number of its own, kept in a save beside the others and
//! multiplying them where the plant is grown. It rewrites the settings
//! that are lengths: the height, the spread, a pot's width and depth (the
//! spread and a stretch of it), the line a hedge or reeds lie along, and
//! the microbricks between a trellis's slats. Everything else is a ratio
//! or a count (fullness, a trunk's girth as a share of the usual, a pot's
//! height in tenths, how many stems) and is left as it is, so the plant
//! is the same plant larger.
//!
//! A hidden multiplier was the other way, and was not taken: every slider
//! would then show a length that is not the plant's, and a save would
//! hold two numbers for one size.
//!
//! What Size reads as is the plant's height against the height its kind
//! starts at ([`size_of`]), so the control shows where the plant is and
//! needs nothing kept: a Height dragged by hand moves it too.

use super::{least_box, usual_box, Tree, MOST_SLATS};
use crate::spec::{snap, Spec};
use glam::DVec3;

/// A setting that Size could not scale as far as it was asked, and was
/// held at its own limit. The rest of the plant was scaled the whole way,
/// so its proportions there are not what they were.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Held {
    /// the setting, as the panel names it
    pub setting: &'static str,
    /// the value it was held at
    pub at: f64,
    /// whether that is its least (and not its most)
    pub least: bool,
    /// whether its most is the one every size slider has (the panel's
    /// Sliders go up to), and not one of its own
    pub sliders: bool,
}

/// How large a plant is, as a percentage: its height against the height
/// its kind starts at (see [`Tree::usual_size`]). 100 for a plant as it
/// starts out.
pub fn size_of(spec: &Spec) -> f64 {
    let usual = Tree::usual_size(spec.tree.kind).0;
    100.0 * spec.rise.unwrap_or(usual) / usual
}

/// `from`, a plant, made `factor` times as large: each length multiplied,
/// rounded to the step its own slider takes (whole cells for a height and
/// a pot's sides, half cells for a spread and a point, whole microbricks
/// for slats), and held within its own least and `most`. Returns the
/// plant and what was held.
///
/// It is always scaled from where a change of Size began (the panel keeps
/// the plant as it was when the drag started), and never step by step
/// from the last frame's plant: rounded each frame, a slow drag would
/// creep, and a value held at its least would never come back.
pub fn resized(from: &Spec, factor: f64, most: f64) -> (Spec, Vec<Held>) {
    let kind = from.tree.kind;
    let mut spec = from.clone();
    let mut held = Vec::new();
    // one length: scaled, rounded to `step`, and held between `least` and `top`
    let mut scale = |setting: &'static str, value: f64, (least, top): (f64, f64), step: f64| {
        let want = (value * factor / step).round() * step;
        let at = want.clamp(least, top.max(least));
        if at != want {
            held.push(Held { setting, at, least: at > want, sliders: at < want && top == most });
        }
        at
    };
    // (a pot is held where it is still built as itself: see `least_box`)
    let [least_wide, least_deep, least_tall] = least_box(kind).unwrap_or([2.0, 2.0, 0.0]);
    let usual = Tree::usual_size(kind).0;
    spec.rise = Some(scale("Height", from.rise.unwrap_or(usual), (Tree::least_height(kind).max(least_tall), most), 1.0));
    if usual_box(kind).is_some() {
        // A pot's depth is twice the radius and its width a stretch of
        // that, each a whole number of cells (see `panel::pot`).
        let (deep, wide) = (2.0 * from.radius, 2.0 * from.radius * from.stretch.x);
        let deep = scale("Depth", deep, (least_deep, most), 1.0);
        let wide = scale("Width", wide, (least_wide, most), 1.0);
        spec.radius = deep / 2.0;
        spec.stretch.x = wide / deep;
    } else {
        spec.radius = scale("Spread", from.radius, (Tree::least_spread(kind), most), 0.5);
    }
    // the line a hedge or reeds lie along, about its middle point: the
    // line's points are lengths too, each from the point at its middle,
    // and the ground they stand on is left where it is
    if Tree::lies_along(kind) && from.points.len() > 1 {
        let middle = from.points[from.points.len() / 2];
        for (point, was) in spec.points.iter_mut().zip(&from.points) {
            let off = (*was - middle) * factor;
            *point = middle + DVec3::new(snap(off.x), snap(off.y), 0.0);
        }
    }
    // (0 is "as its width has it", which follows the width already)
    if from.tree.pot.slats > 0 {
        spec.tree.pot.slats = scale("Microbricks between slats", from.tree.pot.slats as f64, (1.0, MOST_SLATS as f64), 1.0) as i32;
    }
    (spec, held)
}
