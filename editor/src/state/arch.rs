//! An arch's own work: its type, its rise, and its legs.

use super::*;

/// What [`State::set_arch`] does to the form, apart from the menu's arch
/// type: for the panel, which holds the form and the type apart.
pub fn retype_arch(spec: &mut Spec, from: usize, to: usize) {
    {
        let (was, now) = (ARCHES[from].1 == ArchType::Conic, ARCHES[to].1 == ArchType::Conic);
        let p = &mut spec.points;
        if now && !was && p.len() == 2 {
            let rise = spec.rise.unwrap_or_else(|| ArchType::Conic.default_rise(p[0].distance(p[1]) / 2.0));
            let control = brickloft_core::curves::Control::over(p[0], p[1], rise, 1.0, DVec3::Z);
            // (on the lattice as every dot is, where `snapped` would put it)
            p.insert(1, (control.at - 0.5).round() + 0.5);
            spec.weights = vec![1.0; 3];
        } else if was && !now && p.len() == 3 {
            // the crown of the curve as it was, over the middle of the feet
            let w = spec.weights.get(1).copied().filter(|w| *w > 0.0).unwrap_or(1.0);
            let middle = (p[0] + p[2]) / 2.0;
            let crown = (p[1].z - middle.z) * w / (1.0 + w);
            p.remove(1);
            spec.weights.clear();
            spec.rise = (crown > 0.5).then_some(crown.round());
        }
    }
}

impl State {
    /// The ground an arch's legs stand on, in the world's cells: the floor
    /// the view draws under every form but `skip` (an index into `others`)
    /// and, where `skip` is given, the form being edited, which is one of
    /// them then (see `floor::legs_ground`).
    pub fn legs_ground(&self, skip: Option<usize>) -> f64 {
        let edited = self.spec.clone();
        let mut forms: Vec<crate::floor::Placed> = self.others.iter().enumerate().filter(|(i, _)| Some(*i) != skip).map(|(_, item)| (&item.spec, item.place, item.bounds)).collect();
        if skip.is_some() {
            forms.push((&edited, self.place, self.bounds));
        }
        crate::floor::legs_ground(&forms, self.floor_gap)
    }

    /// How high the arch's springing stands above the ground its legs
    /// reach, in microbricks: the panel's Pillar height. Measured at the
    /// lower foot, whose band springs from the bottom of its dot's cell
    /// (see `brickloft_core::spec::legs`, `stance`). `None` but for an
    /// arch with Pillars to the ground ticked.
    ///
    /// Worked out from where the arch stands each time it is asked, and
    /// not kept: kept, it would be a second record of the arch's height,
    /// out of step after every drag of the arch or move of the floor.
    pub fn arch_pillar_height(&self) -> Option<f64> {
        if self.form != Menu::Arch || self.spec.points.len() < 2 {
            return None;
        }
        let s = self.full_spec();
        let ground = s.legs?.ground;
        let p = &s.points;
        Some(p[0].z.min(p[p.len() - 1].z) - 0.5 - ground)
    }

    /// Raise or lower the arch so that its springing stands `height`
    /// microbricks above the ground (the user, 2026-11-23: "a value you
    /// can change for the 'height' of an arch to increase the extent of
    /// the pillars reaching down to the ground"). The whole arch moves, as
    /// a drag of it does, so that its shape, its span and its dots stay as
    /// they are with each other; feet at different heights keep their
    /// difference, the lower set at `height`. By where the arch stands and
    /// not its dots, so that the legs, which reach the floor whatever the
    /// arch's height, grow or shrink to fill. Returns whether it moved.
    pub fn set_arch_pillar_height(&mut self, height: f64) -> bool {
        let Some(now) = self.arch_pillar_height() else { return false };
        // (in units, half a microbrick each, as `place` is kept)
        let by = ((height.max(0.0) - now) * 2.0).round() as i32;
        if by == 0 {
            return false;
        }
        // (a form of a group takes the rest of its group with it, as a drag of it does: see `state::group`)
        let stood = self.stood(Handle::Move);
        let limit = (self.handle_limit() * 2.0) as i32;
        self.place[2] = (self.place[2] + by).clamp(-limit, limit);
        if let Some(stood) = stood {
            self.carry(stood, true);
        }
        self.scene += 1;
        true
    }

    /// Bring the legs of each arch among the others down to the floor as
    /// it now is, and have any whose ground has moved built again (see
    /// [`State::build_owed`]): the floor moves when a form under it is
    /// moved, grown or taken away, and an arch set down earlier kept the
    /// ground it had then. Returns whether any was. Cheap where none has
    /// legs, as each frame asks.
    pub fn settle_legs(&mut self) -> bool {
        let mut moved = false;
        for i in 0..self.others.len() {
            let Some(legs) = self.others[i].spec.legs.filter(|_| matches!(self.others[i].spec.form, Form::Arch(_))) else { continue };
            let item = &self.others[i];
            let ground = self.legs_ground(Some(i)) - item.place[2] as f64 / 2.0 - if on_own_grid(&item.spec) { item.spec.grid_at[2] } else { 0.0 };
            if (ground - legs.ground).abs() > 1e-9 {
                let item = &mut self.others[i];
                item.spec.legs = Some(brickloft_core::spec::Legs { ground, ..legs });
                item.owed = true;
                moved = true;
            }
        }
        moved
    }

    /// Whether the form is a Conic arch: its feet and its control point
    /// between them, and a weight (see `brickloft_core::curves::ArchType::Conic`).
    pub fn conic(&self) -> bool {
        self.form == Menu::Arch && self.spec.points.len() == 3 && ARCHES[self.arch].1 == ArchType::Conic
    }

    /// Choose the arch type `ARCHES[to]`, the type being `ARCHES[from]`.
    ///
    /// A Conic arch has a third point, its control, and the others two
    /// feet and a height. Choosing Conic puts the control twice the arch's
    /// height over the middle of the feet, with weight 1: the parabola of
    /// that height, so the arch keeps its feet and its crown and is the
    /// shape the Parabolic type had (architecture.md §3.2 sets the control
    /// where the curve's end tangents meet; the user asked for no more than
    /// a control and a weight, and the parabola is that control's simplest
    /// place). Leaving Conic drops the control and keeps the crown's height.
    pub fn set_arch(&mut self, from: usize, to: usize) {
        self.arch = to;
        retype_arch(&mut self.spec, from, to);
    }

    pub fn arch_rise(&self) -> f64 {
        let p = &self.spec.points;
        self.spec.rise.unwrap_or_else(|| ARCHES[self.arch].1.default_rise(p[0].distance(p[1]) / 2.0))
    }
}
