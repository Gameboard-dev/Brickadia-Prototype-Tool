//! The rotation keys, Brickadia's own (the user, 2026-11-21): **R** a
//! quarter turn clockwise seen from above, **Numpad 7** and **Numpad 9**
//! clockwise and anticlockwise about the same upright, all within the
//! form's grid; **R held**, which of the six directions of its grid the
//! form's top faces, chosen by where the cursor is about the form's middle
//! on a cube drawn there (`lib.rs` tells a tap from a hold, and
//! `turn_gizmo` draws the cube). In a Bricks form, the bricks picked, or
//! else all of them, as the Quarter turn buttons the keys replace did.
//!
//! The six directions are numbered +x, -x, +y, -y, +z, -z: `2 * axis`, and
//! one more for the low end.

use super::*;
use brickloft_core::shapes::{compose, quarter, ORIENT, UPRIGHT};

/// How long R is held before it is a hold, in milliseconds: shorter is a
/// tap, a quarter turn. A tap is about a tenth of a second; a quarter is
/// enough to tell them apart without the cube waiting to be shown.
pub const HOLD_MS: f64 = 250.0;

/// What each direction is called, by its number.
pub const FACES: [&str; 6] = ["+x", "-x", "+y", "-y", "up", "down"];

/// `times` quarter turns about `axis`, each the one that takes y towards
/// z, z towards x, or x towards y (`shapes::quarter`): about z, that is
/// anticlockwise seen from above, z pointing up.
pub fn quarters(axis: usize, times: usize) -> u8 {
    (0..times % 4).fold(UPRIGHT, |turn, _| compose(turn, quarter(axis % 3)))
}

/// The turn of R and of the numpad keys: a quarter turn about the upright,
/// clockwise seen from above, or anticlockwise.
pub fn about_upright(clockwise: bool) -> u8 {
    quarters(2, if clockwise { 3 } else { 1 })
}

/// The direction a vector mostly points in: its longest part, and its
/// sign (the first of two as long).
pub fn face_of(v: DVec3) -> usize {
    let axis = (0..3).fold(0, |best, k| if v[k].abs() > v[best].abs() { k } else { best });
    2 * axis + (v[axis] < 0.0) as usize
}

/// The direction a thing's top (its own +z) faces once turned to `orientation`.
pub fn up_of(orientation: u8) -> usize {
    let o = ORIENT[orientation as usize % 24];
    let axis = (0..3).find(|&i| o.perm[i] == 2).unwrap_or(2);
    2 * axis + (o.neg >> axis & 1) as usize
}

/// The unit vector of direction `face`.
pub fn along(face: usize) -> DVec3 {
    DVec3::AXES[face / 2 % 3] * if face % 2 == 1 { -1.0 } else { 1.0 }
}

/// The least turn that takes a top facing `up` to face `face`: none, a
/// quarter turn about the axis square to both, or, to face the other way,
/// a half turn about the next axis round.
pub fn standing(up: usize, face: usize) -> u8 {
    let (from, to) = (along(up), along(face));
    if up == face {
        return UPRIGHT;
    }
    if up / 2 == face / 2 {
        return quarters((up / 2 + 1) % 3, 2);
    }
    // a positive quarter turn about from × to takes from to to (the right-hand rule)
    let about = from.cross(to);
    let axis = face_of(about) / 2;
    quarters(axis, if about[axis] > 0.0 { 1 } else { 3 })
}

/// Which face of a cube about `middle`, `half` from it to each face, the
/// cursor's ray chooses: the face it enters by, if it passes through the
/// cube, or else the way from the middle to where the ray passes nearest,
/// so that every face can be had, those turned away too. In the grid's own
/// frame. https://en.wikipedia.org/wiki/Slab_method
pub fn face_at(origin: DVec3, dir: DVec3, middle: DVec3, half: f64) -> usize {
    let (lo, hi) = (middle - DVec3::splat(half), middle + DVec3::splat(half));
    let (mut enter, mut leave, mut by) = (f64::NEG_INFINITY, f64::INFINITY, None);
    for k in 0..3 {
        if dir[k].abs() < 1e-12 {
            if origin[k] < lo[k] || origin[k] > hi[k] {
                enter = f64::INFINITY;
            }
            continue;
        }
        let (a, b) = ((lo[k] - origin[k]) / dir[k], (hi[k] - origin[k]) / dir[k]);
        if a.min(b) > enter {
            (enter, by) = (a.min(b), Some(2 * k + (dir[k] > 0.0) as usize));
        }
        leave = leave.min(a.max(b));
    }
    match by {
        Some(face) if enter <= leave && enter > 0.0 => face,
        _ => {
            let t = (middle - origin).dot(dir) / dir.length_squared().max(1e-12);
            face_of(origin + dir * t - middle)
        }
    }
}

impl State {
    /// A quarter turn about the upright within the form's grid: R and
    /// Numpad 7 clockwise seen from above, Numpad 9 anticlockwise.
    pub fn turn_upright(&mut self, clockwise: bool) {
        self.turn_by(about_upright(clockwise));
    }

    /// Which way the top of what R held turns faces in its grid: the
    /// form's, or in a Bricks form the first brick picked's (or else the
    /// first brick's).
    pub fn top_faces(&self) -> usize {
        if self.is_bricks() {
            let first = self.selection().first().copied().unwrap_or(0);
            return self.spec.bricks.get(first).map_or(4, |b| up_of(b.orientation));
        }
        up_of(self.spec.turned)
    }

    /// Turn what R held turns so that its top faces `face` of its grid,
    /// by the least turn that does (see [`standing`]).
    pub fn stand_towards(&mut self, face: usize) {
        let turn = standing(self.top_faces(), face);
        if turn != UPRIGHT {
            self.turn_by(turn);
        }
    }

    /// The cube R held is chosen on: its middle in the world, and how far
    /// each face is from it. At the arrows' middle (the bricks picked, in a
    /// Bricks form), as wide as they are long.
    pub fn stand_cube(&self) -> Option<(DVec3, f64)> {
        let (middle, reach) = self.gizmo()?;
        Some((middle, reach[0].max(1.5)))
    }

    /// The face of [`State::stand_cube`] the cursor's ray, from `origin`
    /// along `dir` in the world, chooses.
    pub fn stand_face(&self, origin: DVec3, dir: DVec3) -> Option<usize> {
        let (middle, half) = self.stand_cube()?;
        Some(face_at(into_grid(&self.spec, origin), turned_way(self.spec.grid, dir, true), into_grid(&self.spec, middle), half))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn r_and_numpad_7_turn_clockwise_from_above_and_numpad_9_back() {
        // seen from above with z up, clockwise takes +x to -y
        let o = ORIENT[about_upright(true) as usize];
        let x = [0, 1, 2].map(|i| if o.perm[i] == 0 { if o.neg >> i & 1 == 1 { -1 } else { 1 } } else { 0 });
        assert_eq!(x, [0, -1, 0]);
        assert_eq!(compose(about_upright(true), about_upright(false)), UPRIGHT);
        // four make a whole turn, and none tips the top over
        assert_eq!((0..4).fold(UPRIGHT, |t, _| compose(t, about_upright(true))), UPRIGHT);
        assert_eq!(up_of(about_upright(true)), 4);
    }

    #[test]
    fn standing_turns_any_top_to_face_any_way() {
        for o in 0..24u8 {
            for face in 0..6 {
                let turned = compose(o, standing(up_of(o), face));
                assert_eq!(up_of(turned), face, "orientation {o} to face {}", FACES[face]);
            }
            // R and the numpad turn only about the upright: a top up or down stays so, and one to a side stays to a side
            let after = up_of(compose(o, about_upright(true)));
            assert!(if up_of(o) >= 4 { after == up_of(o) } else { after < 4 && after / 2 != up_of(o) / 2 }, "orientation {o}");
        }
        assert_eq!(standing(4, 4), UPRIGHT);
    }

    #[test]
    fn the_face_chosen_is_the_one_the_cursor_enters_by_or_else_the_nearest_way() {
        let middle = DVec3::new(10.0, 0.0, 0.0);
        // looking down from above onto the cube: its top
        assert_eq!(face_at(DVec3::new(10.0, 0.0, 50.0), DVec3::new(0.0, 0.0, -1.0), middle, 2.0), 4);
        // looking along +x into its -x face
        assert_eq!(face_at(DVec3::new(0.0, 0.5, 0.5), DVec3::new(1.0, 0.0, 0.0), middle, 2.0), 1);
        // passing beside it, below: down, though the camera looks across
        assert_eq!(face_at(DVec3::new(0.0, 0.0, -6.0), DVec3::new(1.0, 0.0, 0.0), middle, 2.0), 5);
        // passing beyond its +y side
        assert_eq!(face_at(DVec3::new(0.0, 9.0, 0.0), DVec3::new(1.0, 0.0, 0.0), middle, 2.0), 2);
        // a cube behind the camera is not entered
        assert_eq!(face_at(DVec3::new(20.0, 0.0, 3.0), DVec3::new(1.0, 0.0, 0.0), middle, 2.0), 4);
    }

    /// The keys on the form and on picked bricks; each turn one step of
    /// undo, as the frame loop records one after each key.
    #[test]
    fn the_keys_turn_the_form_and_in_a_bricks_form_the_picked_bricks() {
        let mut state = State::new();
        state.turn_upright(true);
        assert_eq!(state.spec.turned, about_upright(true));
        state.stand_towards(0);
        assert_eq!(state.top_faces(), 0);
        state.stand_towards(4);
        assert_eq!(state.top_faces(), 4);
        // back where it was after a turn clockwise and one back
        state.spec.turned = UPRIGHT;
        state.turn_upright(true);
        state.turn_upright(false);
        assert_eq!(state.spec.turned, UPRIGHT);
        // in a Bricks form, the picked brick alone, by its own top
        use brickloft_core::bricks::{find, Brick};
        state.form = Menu::Bricks;
        let wedge = find("PB_DefaultMicroWedge").unwrap();
        state.spec.bricks = Arc::new(vec![Brick::new(wedge, [0, 0, 0], [255; 4]), Brick::new(wedge, [40, 0, 0], [255; 4])]);
        state.selected = vec![1];
        state.stand_towards(1);
        assert_eq!((up_of(state.spec.bricks[0].orientation), up_of(state.spec.bricks[1].orientation)), (4, 1));
        assert_eq!(state.top_faces(), 1);
        state.turn_upright(false);
        assert_eq!((state.spec.bricks[0].orientation, state.spec.bricks[1].orientation), (UPRIGHT, compose(compose(UPRIGHT, standing(4, 1)), about_upright(false))));
        // with none picked, all of them
        state.selected.clear();
        state.turn_upright(true);
        assert_eq!(state.spec.bricks[0].orientation, about_upright(true));
    }
}
