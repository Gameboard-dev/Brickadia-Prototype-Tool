//! A Plant form's own work: its start by kind, where it is laid, and its height.

use super::*;

/// A plant of `kind` as the editor starts one: its settings and its usual
/// size, laid on its line if it lies along one. The seed is kept, so that
/// going from kind to kind and back finds the same plant.
pub(super) fn usual_plant(spec: &mut Spec, kind: brickloft_core::tree::Kind) {
    use brickloft_core::tree::Tree;
    spec.tree = Tree { seed: spec.tree.seed, ..Tree::of(kind) };
    // (from one kind that lies along a line to another, the line is kept; and a plant in a pot is given its own width)
    spec.stretch = DVec3::ONE;
    usual_sizes(Menu::Plant, spec, |_| false);
    // (the range a lawn's touch saved without one is given: what every form starts with)
    spec.pull_reach = Spec::default().pull_reach;
    lay_line(spec);
}

impl State {
    /// Give a plant that lies along a line (a hedge, reeds, grass) the
    /// points of the line it starts on, three in a row along x, and any
    /// other plant its one point. The point in the middle is there to be
    /// dragged aside, which bends it.
    ///
    /// A hedge had one point and a length worked out from its thickness,
    /// so that making it thicker made it longer (see
    /// `brickloft_core::spec::tree_lay`). Its ends are dots now, and its
    /// length is where they are. A hedge given one point and a stretch
    /// along x is laid as long as that says: MCP's `add_form` and
    /// `update_form` take a hedge that way (see `mcp_tools.json`).
    pub(super) fn lay_tree(&mut self) {
        // (its dots stay on the ground)
        if self.form == Menu::Plant && lay_line(&mut self.spec) {
            self.lock = Lock::Axis(2);
        }
        if self.form == Menu::Landscape {
            lay_lawn(&mut self.spec);
            self.lock = Lock::Axis(2);
        }
    }

    /// The point a plant's height and spread dots stand at: the middle one
    /// of a line's, or its only one. And the way across it there, level.
    pub(super) fn tree_middle(&self) -> (DVec3, DVec3) {
        let p = &self.spec.points;
        let n = p.len() / 2;
        let along = if p.len() >= 2 { (p[(n + 1).min(p.len() - 1)] - p[n.saturating_sub(1)]).truncate().normalize_or_zero() } else { brickloft_core::DVec2::ZERO };
        let across = if along == brickloft_core::DVec2::ZERO { DVec3::X } else { DVec3::new(-along.y, along.x, 0.0) };
        (DVec3::new(p[n].x, p[n].y, p[0].z.floor()), across)
    }

    /// Make the form the tree of `kind` as it starts out: its settings, its
    /// usual size, and its own colours. The seed is kept, so that going
    /// from kind to kind and back finds the same tree.
    ///
    /// The colours come with it because a tree in the one colour a form
    /// starts in is a grey shape: its parts are told apart by colour.
    pub fn usual_tree(&mut self, kind: brickloft_core::tree::Kind) {
        usual_plant(&mut self.spec, kind);
        if brickloft_core::tree::Tree::lies_along(kind) {
            // (its dots stay on the ground)
            self.lock = Lock::Axis(2);
        }
        self.paint = usual_paint(Menu::Plant, &self.spec).unwrap_or_default();
    }

    /// A tree's height.
    /// Whether the form is a plant in a pot, which fills a box (see
    /// `brickloft_core::tree::Pot::furniture`): not the climbing vine,
    /// which is in Potted but grown as a plant is.
    pub fn potted_box(&self) -> bool {
        self.spec.tree.pot.furniture(self.spec.tree.kind, self.spec.tree.seed, false).is_some()
    }

    /// Why the plant's Ivy box was taken off, while its kind, height and
    /// trunk are as they were when it was (see `brickloft_core::tree::settle`):
    /// a change of any of them may make room for ivy again, and then the
    /// box is there to tick and the note goes.
    pub fn ivy_note(&self) -> Option<&str> {
        let key = self.ivy_key();
        self.ivy_note.as_ref().filter(|(_, was)| *was == key && self.form == Menu::Plant).map(|(note, _)| note.as_str())
    }

    /// What decides whether a plant may have ivy: its kind, height and trunk.
    pub fn ivy_key(&self) -> String {
        let t = &self.spec.tree;
        format!("{:?} {:?} {}", t.kind, self.spec.rise, t.girth)
    }

    pub fn tree_height(&self) -> f64 {
        let usual = if self.form == Menu::Landscape { brickloft_core::grass::USUAL_SIZE.0 } else { brickloft_core::tree::Tree::usual_size(self.spec.tree.kind).0 };
        self.spec.rise.unwrap_or(usual)
    }
}
