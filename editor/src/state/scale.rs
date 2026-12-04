//! Shift + drag on a light blue size dot (the user, 2026-11-20): the whole
//! form grows or shrinks, its width, depth and height together, by one
//! factor, about the point it stands on (a cube's and a piece of
//! furniture's middle, a plant's, a maze's or a pillar's foot, the middle
//! between an arch's feet), so that it stays as symmetric as it was. One
//! step to undo, as any drag is.
//!
//! The factor is how far along the line from that point through the dot
//! the cursor has gone, against how far the dot was: measured from the
//! form as it was when the dot was taken hold of, and never from the last
//! frame's, so that rounding does not creep in as it is dragged. A plain
//! drag of the same dot still changes its one size (`handles`).

use super::*;

/// A uniform scale under way (see the module).
#[derive(Clone, Debug)]
pub struct Uniform {
    /// the form as it was when its dot was taken hold of
    spec: Spec,
    /// its height then, where it is one of its sizes: its own `rise`, or the
    /// one worked out for it (a plant's, a maze's, a pillar's)
    rise: Option<f64>,
    /// the point that stays put, and the dot, where they are in the workspace
    anchor: DVec3,
    dot: DVec3,
}

impl State {
    /// Take hold of size dot `handle` to scale the whole form by it (Shift
    /// held as it is pressed). Whether it is: a dot of a size, of a form
    /// that is not placed bricks, which are each the game's own sizes, nor
    /// a landscape, whose size is the outline of its points; that is said.
    pub fn hold_uniform(&mut self, handle: Handle) -> bool {
        self.uniform = None;
        if !matches!(handle, Handle::Radius | Handle::Rise | Handle::Side(_)) || self.is_bricks() || self.spec.points.is_empty() {
            return false;
        }
        if self.form == Menu::Landscape {
            self.toast = Some(("A landscape is not scaled as a whole by Shift + drag: its size is the outline of its points. The dot was dragged alone.".into(), None));
            return false;
        }
        let Some(&(_, dot)) = self.dots().iter().find(|(h, _)| *h == handle) else { return false };
        let p = &self.spec.points;
        let foot = match self.form {
            Menu::Arch if p.len() >= 2 => (p[0] + p[p.len() - 1]) / 2.0,
            Menu::Plant => self.tree_middle().0,
            _ => p[0],
        };
        let anchor = foot + self.standing();
        if dot.distance(anchor) < 0.5 {
            return false;
        }
        let rise = self.spec.rise.or(match self.form {
            Menu::Plant => Some(self.tree_height()),
            Menu::Maze => Some(self.maze_height().0),
            Menu::Pillar => Some(self.pillar_height().1),
            _ => None,
        });
        self.uniform = Some(Uniform { spec: self.spec.clone(), rise, anchor, dot });
        true
    }

    /// The form scaled by as far as the cursor's ray, from `origin` along
    /// `dir`, has taken its dot along the line from its anchor.
    pub(super) fn drag_uniform(&mut self, origin: DVec3, dir: DVec3) {
        let Some(u) = self.uniform.clone() else { return };
        let span = u.dot - u.anchor;
        let length = span.length();
        let Some(gone) = along_line(u.dot, span / length, origin, dir) else { return };
        let factor = ((length + gone) / length).max(0.01);
        self.spec = scaled(&u.spec, u.rise, factor, self.handle_limit());
    }
}

/// `spec`, of height `rise` where that is one of its sizes, scaled by
/// `factor` about the point it stands on:
/// its radius, its height, and an arch's feet's distances from their middle, each
/// to the half microbrick, as a dot drags them; its stretch, and so its
/// proportions, as they were. Its thickness and depth are left, being a
/// wall's and a band's and not the form's size.
pub fn scaled(spec: &Spec, rise: Option<f64>, factor: f64, limit: f64) -> Spec {
    let mut out = spec.clone();
    out.radius = snap(spec.radius * factor).clamp(0.5, limit);
    out.rise = rise.map(|r| snap(r * factor).clamp(1.0, limit));
    if matches!(spec.form, brickloft_core::spec::Form::Arch(_)) && spec.points.len() >= 2 {
        let middle = (spec.points[0] + spec.points[spec.points.len() - 1]) / 2.0;
        for (to, from) in out.points.iter_mut().zip(&spec.points) {
            let p = middle + (*from - middle) * factor;
            *to = DVec3::new(snap(p.x), snap(p.y), snap(p.z));
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A cube dragged by its top dot with Shift grows on every side about
    /// its middle, keeping its proportions (the user, 2026-11-20); a plain
    /// drag of the same dot then moves its top alone, as before.
    #[test]
    fn shift_dragging_a_size_dot_scales_the_whole_form_about_its_middle() {
        let mut state = State::new();
        state.form = Menu::Cube;
        state.preset();
        state.spec.stretch = DVec3::new(1.0, 0.5, 0.25);
        state.refresh(|| 0.0);
        let before = state.spec.clone();
        let top = state.dots().into_iter().find(|(h, _)| *h == Handle::Side(5)).unwrap().1;
        let middle = before.points[0] + state.standing();
        assert!(state.hold_uniform(Handle::Side(5)));
        // the cursor's ray, level, passing the line up through the middle twice as high as the top
        let to = middle + (top - middle) * 2.0;
        state.drag(Handle::Side(5), to - DVec3::Y * 100.0, DVec3::Y, DVec3::Y);
        assert_eq!(state.spec.radius, snap(before.radius * 2.0));
        assert_eq!((state.spec.stretch, state.spec.points[0]), (before.stretch, before.points[0]), "the cube's proportions or middle changed");
        // a plain drag after it is a plain drag: the top alone
        state.uniform = None;
        let plain = state.spec.clone();
        let top = state.dots().into_iter().find(|(h, _)| *h == Handle::Side(5)).unwrap().1;
        state.drag(Handle::Side(5), top + DVec3::Z * 3.0 - DVec3::Y * 100.0, DVec3::Y, DVec3::Y);
        assert_eq!(state.spec.radius, plain.radius);
        assert_ne!(state.spec.stretch.z, plain.stretch.z);
        assert_eq!(state.spec.stretch.x, plain.stretch.x);
    }

    #[test]
    fn a_plant_grows_wider_and_taller_together_and_a_landscape_is_not_scaled() {
        let mut state = State::new();
        state.form = Menu::Plant;
        state.preset();
        state.refresh(|| 0.0);
        let (radius, height) = (state.spec.radius, state.tree_height());
        assert!(state.hold_uniform(Handle::Rise));
        let (foot, _) = state.tree_middle();
        let at = foot + state.standing() + DVec3::Z * height * 1.5;
        state.drag(Handle::Rise, at - DVec3::X * 100.0, DVec3::X, DVec3::X);
        assert_eq!(state.spec.radius, snap(radius * 1.5));
        assert_eq!(state.spec.rise, Some(snap(height * 1.5)));
        assert!(!state.hold_uniform(Handle::Point(0)), "a point is no size");
        state.form = Menu::Landscape;
        assert!(!state.hold_uniform(Handle::Rise));
        assert!(state.toast.as_ref().is_some_and(|t| t.0.contains("landscape")));
    }

    /// The eyedropper's colour of a brick: the form's colour where the ray
    /// meets it, a placed brick's own, and none off the bricks.
    #[test]
    fn the_colour_at_a_brick_is_the_colour_it_is_drawn() {
        let mut state = State::new();
        state.refresh(|| 0.0);
        state.paint.colours = vec![[12, 34, 56, 255]];
        state.paint.mode = crate::paint::Mode::Solid;
        let (lo, hi) = state.bounds.unwrap();
        // (where a ray along x meets its low x face, half way up and across, as the view's pick gives it)
        let face = DVec3::new(lo[0] as f64, (lo[1] + hi[1]) as f64 / 2.0, (lo[2] + hi[2]) as f64 / 2.0) + state.standing();
        let world = out_of_grid(&state.spec, face);
        assert_eq!(state.colour_at(0, world, DVec3::X), Some([12, 34, 56, 255]));
        assert_eq!(state.colour_at(0, world + DVec3::Z * 500.0, DVec3::X), None);
        assert_eq!(state.colour_at(3, world, DVec3::X), None, "a form that is not there");
    }

    #[test]
    fn an_arch_scales_its_feet_apart_about_their_middle() {
        let spec = Spec { form: brickloft_core::spec::Form::Arch(brickloft_core::curves::ArchType::Round), points: vec![DVec3::new(-10.0, 0.0, 0.0), DVec3::new(10.0, 0.0, 0.0)], rise: Some(8.0), radius: 3.0, ..Spec::default() };
        let out = scaled(&spec, spec.rise, 1.5, 1000.0);
        assert_eq!(out.points, [DVec3::new(-15.0, 0.0, 0.0), DVec3::new(15.0, 0.0, 0.0)]);
        assert_eq!((out.rise, out.radius), (Some(12.0), 4.5));
    }
}
