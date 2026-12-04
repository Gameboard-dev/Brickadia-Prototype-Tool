//! The Foliage Brush (the user, 2026-11-21: paint foliage onto a
//! landscape): with it on, Alt + drag over a landscape paints what its
//! Type says where the brush goes, as thickly as its Intensity says, or
//! with Remove clears it.
//!
//! Grass is tufts: a touch of the brush that thickens or thins the tufts
//! over its range and leaves the ground as it is (`spec::TUFTS`, see
//! `brickloft_core::tree::Sculpt::tufts`), made again along the stroke as
//! a stroke of touches is (`drag_handle`). Fungi, Tree and Flower are
//! plants of the landscape's Climate of that kind, found as Randomize
//! finds them, on the ground as it is, at the Intensity as a density of
//! that one group (`land::planted`), once at the press, and set down as
//! the brush comes within its range of each: so they stand where a plant
//! may stand and are spaced and coloured as Randomize's are, and carry
//! its mark, which keeps them on the ground the brush later moves
//! (`State::follow_ground`). Finding them once at the press and not at
//! each step keeps a stroke to one planting, some tens of milliseconds,
//! however long it is.
//!
//! A stroke is one step to undo: the workspace is noted only while no drag
//! is under way (`history`).

use super::*;
use brickloft_core::DVec2;

/// What the Foliage Brush paints.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum FoliageKind {
    Grass,
    Fungi,
    Tree,
    Flower,
}

impl FoliageKind {
    pub const ALL: [FoliageKind; 4] = [FoliageKind::Grass, FoliageKind::Fungi, FoliageKind::Tree, FoliageKind::Flower];

    pub fn name(self) -> &'static str {
        match self {
            FoliageKind::Grass => "Grass",
            FoliageKind::Fungi => "Fungi",
            FoliageKind::Tree => "Tree",
            FoliageKind::Flower => "Flower",
        }
    }

    /// The plants' category it paints, none for grass.
    fn category(self) -> Option<brickloft_core::tree::Category> {
        use brickloft_core::tree::Category;
        match self {
            FoliageKind::Grass => None,
            FoliageKind::Fungi => Some(Category::Fungi),
            FoliageKind::Tree => Some(Category::Tree),
            FoliageKind::Flower => Some(Category::Flower),
        }
    }
}

/// The Foliage Brush's settings, which are the editor's as the Brush's
/// are (what a stroke leaves is saved: touches of grass, and plants).
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Foliage {
    pub on: bool,
    pub kind: FoliageKind,
    /// 0 to 100: how thick the tufts are, or how densely the plants stand
    pub intensity: i32,
    /// clear what the brush reaches instead of painting it
    pub remove: bool,
}

impl Default for Foliage {
    fn default() -> Foliage {
        Foliage { on: false, kind: FoliageKind::Grass, intensity: 60, remove: false }
    }
}

/// A stroke of plants under way: the plants found for it, not yet set
/// down, each with where it stands from the lawn's place in units.
pub(super) struct Stroke {
    waiting: Vec<landscape::Sown>,
}

impl State {
    /// The Foliage Brush pressed at `at`, a place in the view over the
    /// lawn being edited: grass, a touch of tufts to drag as a stroke; a
    /// plant kind, its plants found and those in range set down (or with
    /// Remove, those in range taken away). The handle the drag goes on
    /// with. (`State::add_pull` with the brush on.)
    pub(super) fn foliage_press(&mut self, at: DVec3) -> Option<Handle> {
        let foliage = self.foliage;
        let Some(category) = foliage.kind.category() else {
            if self.spec.pulls.len() >= brickloft_core::spec::MOST_TOUCHES {
                return None;
            }
            let on = self.on_lawn(at);
            let turn = brickloft_core::spec::Turn::of(&self.spec.snapped());
            let amount = if foliage.remove { 0.0 } else { foliage.intensity as f64 };
            self.spec.pulls.push((turn.back(DVec3::new(on.x.round(), on.y.round(), self.spec.points.first().map_or(0.0, |p| p.z))), DVec3::new(self.brush.range, brickloft_core::spec::TUFTS, amount)));
            (self.held_touch, self.touch_anchor, self.touched) = (None, None, None);
            return Some(Handle::Pull(self.spec.pulls.len() - 1));
        };
        self.foliage_stroke = None;
        if !foliage.remove {
            // (a seed of the stroke's own, so that one stroke over another's ground finds other plants)
            self.foliage_strokes += 1;
            let seed = self.spec.grass.landscape.wrapping_mul(1000).wrapping_add(self.foliage_strokes);
            let density = brickloft_core::grass::land::Density { trees: 0, bushes: 0, flowers: 0, fungi: 0, ranges: brickloft_core::grass::land::Ranges::of(&self.spec.grass) };
            let density = match category {
                brickloft_core::tree::Category::Fungi => brickloft_core::grass::land::Density { fungi: foliage.intensity, ..density },
                brickloft_core::tree::Category::Flower => brickloft_core::grass::land::Density { flowers: foliage.intensity, ..density },
                _ => brickloft_core::grass::land::Density { trees: foliage.intensity, ..density },
            };
            let lawn = fitted(self.most_cells, &self.full_spec());
            let Some(ground) = brickloft_core::spec::lawn_ground(&lawn) else { return None };
            let planting = brickloft_core::grass::land::planted(&ground, seed, density, self.spec.grass.climate, self.most_plant_bricks.0);
            let waiting = landscape::sown(&self.spec, &planting).into_iter().filter(|s| s.kind.plant().category == category).collect();
            self.foliage_stroke = Some(Stroke { waiting });
        }
        self.foliage_paint(self.on_lawn(at));
        Some(Handle::Foliage)
    }

    /// The Foliage Brush dragged on to where the view's ray from `origin`
    /// along `dir` meets the lawn's level.
    pub(super) fn foliage_drag(&mut self, origin: DVec3, dir: DVec3) {
        if dir.z.abs() < 1e-6 {
            return;
        }
        let level = self.standing().z + self.spec.points.first().map_or(0.0, |p| p.z);
        let along = (level - origin.z) / dir.z;
        if along > 0.0 && along < 2000.0 {
            let hit = origin + dir * along;
            self.foliage_paint(self.on_lawn(hit));
        }
    }

    /// Where a place in the view is from the lawn's place, in cells on its grid.
    fn on_lawn(&self, at: DVec3) -> DVec3 {
        into_grid(&self.spec, at) - self.standing()
    }

    /// Set down the stroke's plants within the brush's range of `at` (from
    /// the lawn's place, in cells), or with Remove take away the plants
    /// of the brush's kind standing on this lawn within it.
    fn foliage_paint(&mut self, at: DVec3) {
        let (range, lawn) = (self.brush.range, self.place);
        let near = |from_lawn: [i32; 3]| DVec2::new(from_lawn[0] as f64 / 2.0, from_lawn[1] as f64 / 2.0).distance(at.truncate()) <= range;
        if self.foliage.remove {
            let category = self.foliage.kind.category();
            let before = self.others.len();
            self.others.retain(|o| !(o.spec.form == Form::Tree && Some(o.spec.tree.kind.plant().category) == category && State::marked_from(&o.spec, o.place, lawn) && near([0, 1, 2].map(|k| o.place[k] - lawn[k]))));
            if self.others.len() != before {
                self.scene += 1;
            }
            return;
        }
        let Some(stroke) = self.foliage_stroke.as_mut() else { return };
        let (now, later): (Vec<landscape::Sown>, Vec<landscape::Sown>) = std::mem::take(&mut stroke.waiting).into_iter().partition(|s| near(s.from_lawn));
        stroke.waiting = later;
        for landscape::Sown { spec, paint, from_lawn, .. } in now {
            let place = [0, 1, 2].map(|k| lawn[k] + from_lawn[k]);
            self.others.push(Item { spec, paint, place, built: Default::default(), bounds: None, picked: false, owed: true });
        }
    }
}
