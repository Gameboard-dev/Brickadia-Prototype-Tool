//! The forms of the menu ([`Menu`]) and how each starts: its points,
//! sizes and colours, and [`State::preset`], a form started from an
//! example of itself (moved out of `state.rs` by concern, 2026-11-20).

use super::*;

/// A form as the menu has it.
///
/// The menu's entries were places in a list of names, `usize` constants
/// checked by hand: one at a time, in groups through `matches!`, and by
/// their order in the list (`form <= BEZIER` for a curve, when a Bézier
/// curve had an entry of its own; it is Spline's Bézier mode, [`State::pulled`],
/// since 2026-11-18). A group left
/// a form out without a word from the compiler, and a translation to the
/// core's `Form` that missed one built a revolve. Here each trait of a
/// form is a method that is an exhaustive `match`, and so is every place
/// that tells forms apart, so that a form added here does not build until
/// each of them has decided what it is for it.
///
/// A torus is the Circle as a round tube, and an arc through three points
/// is an Arch with three, so neither has an entry. Imported is not in the
/// menu ([`Menu::OFFERED`]): a mesh is opened by dropping or pasting its
/// file. Nor is Bricks: it holds the bricks dropped from the palette, which
/// is over the view whatever form is edited, and the first brick dropped
/// on a grid makes one (the user, 2026-11-18). A save names its forms in words and not by these (see
/// `brickloft_core::report::spec_text`), so their order is the menu's
/// alone.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Menu {
    Arch,
    Circle,
    Spline,
    Sphere,
    Revolve,
    Pyramid,
    Cube,
    Plant,
    /// a lawn, with its water, its ground and Randomize (`Form::Landscape`)
    Landscape,
    Furniture,
    Maze,
    /// a pillar or a colonnade of them (`Form::Pillar`)
    Pillar,
    Imported,
    /// Game bricks placed one at a time from the palette, or pasted from
    /// the game (see `brickloft_core::bricks`)
    Bricks,
}

impl Menu {
    /// The entries of the Form list, in its order. (Plant, then Furniture
    /// and the Maze after it, as they were asked for.) Bricks was last, and
    /// the palette was reached by choosing it; the user asked for the
    /// palette in every form instead (2026-11-18). The Pillar came in
    /// phase 8, after the Maze.
    pub const OFFERED: [Menu; 12] = [Menu::Arch, Menu::Circle, Menu::Spline, Menu::Sphere, Menu::Revolve, Menu::Pyramid, Menu::Cube, Menu::Plant, Menu::Landscape, Menu::Furniture, Menu::Maze, Menu::Pillar];

    /// What the menu and the workspace's list call it.
    pub fn name(self) -> &'static str {
        match self {
            Menu::Arch => "Arch",
            Menu::Circle => "Circle",
            Menu::Spline => "Spline",
            Menu::Sphere => "Sphere",
            Menu::Revolve => "Revolve",
            Menu::Pyramid => "Pyramid",
            Menu::Cube => "Cube",
            Menu::Plant => "Plant",
            Menu::Landscape => "Landscape",
            Menu::Furniture => "Furniture",
            Menu::Maze => "Maze",
            Menu::Pillar => "Pillar",
            Menu::Imported => "Imported",
            Menu::Bricks => "Bricks",
        }
    }

    /// The entry a form of the core's is under.
    pub fn of(form: Form) -> Menu {
        match form {
            // an arc through three points is an arch with three
            Form::Arch(_) | Form::Arc => Menu::Arch,
            Form::Circle => Menu::Circle,
            Form::Spline => Menu::Spline,
            // (Spline's Bézier mode: see `State::pulled`)
            Form::Bezier => Menu::Spline,
            Form::Sphere => Menu::Sphere,
            Form::Revolve => Menu::Revolve,
            Form::Pyramid => Menu::Pyramid,
            Form::Cube => Menu::Cube,
            Form::Tree => Menu::Plant,
            Form::Landscape => Menu::Landscape,
            Form::Furniture => Menu::Furniture,
            Form::Maze => Menu::Maze,
            Form::Pillar => Menu::Pillar,
            Form::Imported => Menu::Imported,
            Form::Bricks => Menu::Bricks,
        }
    }

    /// Whether it is built from a description of its parts and not fitted
    /// to a surface: a plant is grown, furniture is boards, a maze is its
    /// cells, a mesh is what its file says. None of them has a fill, a
    /// wall of its own to thicken, a mirror image, or anything for the
    /// best-fit search to tune, and each has colours of its own parts.
    pub fn laid_out(self) -> bool {
        match self {
            Menu::Plant | Menu::Landscape | Menu::Furniture | Menu::Maze | Menu::Pillar | Menu::Imported | Menu::Bricks => true,
            Menu::Arch | Menu::Circle | Menu::Spline | Menu::Sphere | Menu::Revolve | Menu::Pyramid | Menu::Cube => false,
        }
    }

    /// Whether it is a curve drawn as a band or a tube along a line: a
    /// depth, a round section and the Simplify setting are its.
    pub fn curve(self) -> bool {
        match self {
            Menu::Arch | Menu::Circle | Menu::Spline => true,
            Menu::Sphere | Menu::Revolve | Menu::Pyramid | Menu::Cube | Menu::Plant | Menu::Landscape | Menu::Furniture | Menu::Maze | Menu::Pillar | Menu::Imported | Menu::Bricks => false,
        }
    }

    /// Whether its size is one radius, with a dot for it and a Radius
    /// slider (half its base, for a pyramid).
    pub fn one_radius(self) -> bool {
        match self {
            Menu::Circle | Menu::Sphere | Menu::Pyramid | Menu::Pillar => true,
            Menu::Arch | Menu::Spline | Menu::Revolve | Menu::Cube | Menu::Plant | Menu::Landscape | Menu::Furniture | Menu::Maze | Menu::Imported | Menu::Bricks => false,
        }
    }
}

pub const ARCHES: [(&str, ArchType); 6] = [
    ("Round", ArchType::Round),
    ("Pointed", ArchType::Pointed),
    ("Triangular", ArchType::Triangular),
    ("Elliptical", ArchType::Elliptical),
    ("Catenary", ArchType::Catenary),
    ("Conic", ArchType::Conic),
];

/// The modes of the Spline entry, by what its Curve list calls them: a
/// curve through its points (`Form::Spline`), or a Bézier curve pulled
/// towards them (`Form::Bezier`), which had an entry of its own until
/// 2026-11-18, when the user had it made a mode of Spline.
pub const SPLINES: [(&str, Form); 2] = [("Through its points", Form::Spline), ("Bézier, pulled towards them", Form::Bezier)];

/// The points a form of the menu's `form` starts from, and their weights
/// (a Conic arch's, a Bézier curve's): where the editor sets one down, and
/// what a form added from outside gets if it is given none of its own.
/// For furniture `radius` is half its height (see [`half_height`]).
pub fn usual_points(form: Menu, radius: f64) -> (Vec<DVec3>, Vec<f64>) {
    match form {
        Menu::Arch => (vec![cell(-8.0, 0.0, 0.0), cell(8.0, 0.0, 0.0)], Vec::new()),
        // on the floor (a mesh's point is its foot: see `brickloft_core::mesh::Stood::new`)
        // (a Bricks form's point is not read: its bricks are where they are)
        Menu::Circle | Menu::Pyramid | Menu::Plant | Menu::Landscape | Menu::Maze | Menu::Pillar | Menu::Imported | Menu::Bricks => (vec![cell(0.0, 0.0, 0.0)], Vec::new()),
        // standing on the floor
        Menu::Cube => (vec![cell(0.0, 0.0, radius.floor())], Vec::new()),
        // Standing on the floor too. Its point is its middle, as a
        // cube's is, so half its height up: exactly, and not in the
        // cell below as a cube's is, since its height is whatever its
        // kind starts at and may be even.
        Menu::Furniture => (vec![DVec3::new(0.5, 0.5, radius)], Vec::new()),
        Menu::Spline => (vec![cell(-10.0, 0.0, 0.0), cell(-4.0, 0.0, 6.0), cell(4.0, 0.0, 2.0), cell(10.0, 0.0, 8.0)], Vec::new()),
        // resting on the floor
        Menu::Sphere => (vec![cell(0.0, 0.0, radius.ceil())], Vec::new()),
        // a profile, from the top down
        Menu::Revolve => (vec![cell(0.0, 0.0, 10.0), cell(5.0, 0.0, 8.0), cell(8.0, 0.0, 0.0)], Vec::new()),
    }
}

/// What [`usual_points`] is to be given for a form's radius: the radius,
/// or for furniture half its height, which is what stands it on the
/// floor. Its radius is half its depth (see `State::usual_furniture`).
pub fn half_height(form: Menu, spec: &Spec) -> f64 {
    if form == Menu::Furniture { (2.0 * spec.radius * spec.stretch.z).round() / 2.0 } else { spec.radius }
}

/// The spec the editor starts every form from: the core's own defaults,
/// which are the closest fit regardless of brick count, made to balance
/// fit against brick count. A brick must bring the fit a quarter of a
/// microbrick closer to be used, and the brick size is chosen to keep
/// within a budget.
pub(super) fn editor_spec() -> Spec {
    Spec { simplify: 0.25, grain: 0, budget: 2500, ..Spec::default() }
}

/// Give a form of the menu's `form` the sizes the editor starts one of
/// its kind at, but those `given` says the caller has chosen (by the name
/// a setting has in a saved form's text).
///
/// One decision for the panel, `State`, Randomize and MCP's `add_form`,
/// which each wrote it out before. A form's usual radius each way is a
/// crate for furniture, a twig for a tree and too narrow to build for a
/// maze, so a form laid out has sizes of its own; the others start from
/// the core's defaults and have nothing to set here.
pub fn usual_sizes(form: Menu, spec: &mut Spec, given: impl Fn(&str) -> bool) {
    match form {
        Menu::Plant => {
            let (height, spread) = brickloft_core::tree::Tree::usual_size(spec.tree.kind);
            if !given("radius") {
                spec.radius = spread;
            }
            if !given("rise") {
                spec.rise = Some(height);
            }
            // (a window box or a trellis is wider than it is deep: its width is a stretch of its depth, as when it was furniture)
            if let (Some([wide, deep, _]), false) = (brickloft_core::tree::usual_box(spec.tree.kind), given("stretch")) {
                spec.stretch = DVec3::new(wide / deep, 1.0, 1.0);
            }
        }
        // (its blades' length; it reaches no further than its dots, see `lay_lawn`)
        Menu::Landscape => {
            let (height, _) = brickloft_core::grass::USUAL_SIZE;
            if !given("radius") {
                spec.radius = 0.0;
            }
            if !given("rise") {
                spec.rise = Some(height);
            }
        }
        // (its size is a cube's, half a side and a stretch: the two are one choice)
        Menu::Furniture if !given("radius") && !given("stretch") => (spec.radius, spec.stretch) = brickloft_core::furniture::Furniture::usual_form(spec.furniture.kind),
        Menu::Furniture => {}
        Menu::Maze => {
            use brickloft_core::maze::{USUAL_HEDGE, USUAL_HEIGHT, USUAL_SIZE};
            if !given("radius") {
                spec.radius = USUAL_SIZE.0;
            }
            // (hedge walls start as thick as the Texture list makes them on choosing hedge)
            if !given("thick") {
                spec.thick = if spec.maze.hedge { USUAL_HEDGE } else { USUAL_SIZE.1 };
            }
            if !given("rise") {
                spec.rise = Some(USUAL_HEIGHT);
            }
        }
        // (24 across: thick enough for every order's capital, and fluted)
        Menu::Pillar => {
            if !given("radius") {
                spec.radius = USUAL_PILLAR_RADIUS;
            }
        }
        // (filled, at the size a mesh is opened at)
        Menu::Imported => {
            if !given("radius") {
                spec.radius = USUAL_MESH_RADIUS;
            }
            if !given("fill") {
                spec.fill = true;
            }
        }
        Menu::Arch | Menu::Circle | Menu::Spline | Menu::Sphere | Menu::Revolve | Menu::Pyramid | Menu::Cube | Menu::Bricks => {}
    }
}

/// The colours a form of the menu's `form` starts in if it has colours of
/// its own: a form laid out, its parts' (a tree in one colour is a grey
/// shape, and a bookcase a block); any other, its texture's (a hedge, the
/// stepping stones or a mosaic, which in one colour would not show at
/// all). `None` for a plain form.
pub fn usual_paint(form: Menu, spec: &Spec) -> Option<Paint> {
    use crate::paint::{furniture_paint, maze_palettes, maze_texture, palette, Mode};
    let pattern = |colours: Vec<crate::paint::Rgba>| Some(Paint { mode: Mode::Pattern, colours, ..Paint::default() });
    match form {
        Menu::Plant => pattern(palette(brickloft_core::tree::KINDS[spec.tree.kind as usize].1).to_vec()),
        // (its climate's ground: see `paint::grass_set_of`)
        Menu::Landscape => pattern(crate::paint::palettes("grass").swap_remove(crate::paint::grass_set_of(spec.grass.climate))),
        Menu::Furniture => pattern(furniture_paint(&spec.furniture).to_vec()),
        // (its parts in stone a shade apart: see `brickloft_core::pillar::SHAFT`)
        Menu::Pillar => pattern(palette("pillar").to_vec()),
        // (a maze's go by what its walls are)
        Menu::Maze => pattern(maze_palettes(maze_texture(spec))[0].clone()),
        // (a mesh's own, if it has any)
        Menu::Imported => crate::import::paint_of(spec),
        // (each brick has its own colour, and the paint is not read)
        Menu::Bricks => None,
        Menu::Arch | Menu::Circle | Menu::Spline | Menu::Sphere | Menu::Revolve | Menu::Pyramid | Menu::Cube => texture_of(form, spec).and_then(|texture| pattern(palette(texture).to_vec())),
    }
}

impl State {
    /// Start the chosen form from a sensible example of itself.
    pub fn preset(&mut self) {
        self.raised = None;
        self.preset_settings();
        let (points, weights) = usual_points(self.form, half_height(self.form, &self.spec));
        (self.spec.points, self.spec.weights) = (points, weights);
        // (an arch set down as a Conic has its control: see `set_arch`)
        if self.form == Menu::Arch && ARCHES[self.arch].1 == ArchType::Conic {
            self.set_arch(0, self.arch);
        }
        self.lay_tree();
    }

    /// The part of [`State::preset`] that is not the form's points.
    pub(super) fn preset_settings(&mut self) {
        let s = &mut self.spec;
        s.weights.clear();
        s.pulls.clear();
        s.rise = None;
        s.closed = false;
        s.tube = false;
        s.fill = false;
        self.cut = Cut::Whole;
        self.lock = Lock::Free;
        // Curves stand on the floor, as they will in the game. Solids start
        // lifted clear of it, so that the camera can get underneath and look
        // up into a dome or a hollow shell.
        self.floor_gap = match self.form {
            Menu::Sphere | Menu::Revolve => 8.0,
            Menu::Arch | Menu::Circle | Menu::Spline | Menu::Pyramid | Menu::Cube | Menu::Plant | Menu::Landscape | Menu::Furniture | Menu::Maze | Menu::Pillar | Menu::Imported | Menu::Bricks => 0.0,
        };
        match self.form {
            // an arch stays in its upright plane, and so do the other curves drawn through points, and a profile
            Menu::Arch | Menu::Spline | Menu::Revolve => self.lock = Lock::Axis(1),
            Menu::Circle => {}
            Menu::Sphere => s.fill = true,
            Menu::Pyramid => {
                // half a cell more than a whole radius, so that its base
                // ends on the lattice about a cell's centre
                s.radius = s.radius.floor() + 0.5;
                s.fill = true;
            }
            Menu::Cube => {
                // The same each way, an odd number of microbricks, so that
                // it is centred on the cell its middle dot is in; and
                // solid, since a floor or a wall is what it is mostly made
                // into.
                s.radius = s.radius.floor() + 0.5;
                s.stretch = DVec3::ONE;
                s.fill = true;
            }
            Menu::Plant => {
                let kind = s.tree.kind;
                self.usual_tree(kind);
            }
            Menu::Landscape => self.usual_landscape(),
            Menu::Furniture => {
                let kind = s.furniture.kind;
                self.usual_furniture(kind);
            }
            Menu::Maze => self.usual_maze(),
            Menu::Pillar => {
                usual_sizes(Menu::Pillar, s, |_| false);
                self.paint = usual_paint(Menu::Pillar, &self.spec).unwrap_or_default();
            }
            Menu::Imported => self.usual_import(),
            Menu::Bricks => self.usual_bricks(),
        }
    }

    /// Make the form the furniture of `kind` as it starts out: its
    /// settings, its usual size, and its own colours, standing where it
    /// stood. The seed is kept, as a tree's is.
    ///
    /// The colours come with it for a tree's reason: a bookcase in one
    /// colour is a block, since its books are told apart by colour alone.
    ///
    /// Its size is kept as a cube's is, half a side and a stretch along
    /// each axis, so that everything that resizes a cube (the dots on its
    /// sides, Ctrl + scroll) resizes it with no code of its own (see
    /// `brickloft_core::furniture::Furniture::usual_form`).
    pub fn usual_furniture(&mut self, kind: brickloft_core::furniture::Kind) {
        use brickloft_core::furniture::Furniture;
        let tall = Furniture::usual_size(kind)[2];
        // (the floor it stands on now, to stand on it still at its new height)
        let snapped = self.spec.snapped();
        let floor = snapped.points.first().map(|middle| brickloft_core::spec::cube_sides(&snapped, *middle)[2].0);
        // (and the seed with it: a chair made from a table of a set is a chair of that set)
        self.spec.furniture = Furniture { seed: self.spec.furniture.seed, ..Furniture::of(kind) };
        usual_sizes(Menu::Furniture, &mut self.spec, |_| false);
        if let (Some(floor), Some(middle)) = (floor, self.spec.points.first_mut()) {
            middle.z = floor + tall / 2.0;
        }
        self.paint = usual_paint(Menu::Furniture, &self.spec).unwrap_or_default();
    }

    /// Give every other piece of furniture in the workspace the seed and
    /// the colours of the one being edited, so that they are a set: the
    /// same legs, the same weight, the same wood (see
    /// `brickloft_core::furniture::Set`). A bookcase is left as it is, its
    /// seed being its books. Returns how many were changed. One step to undo.
    pub fn match_furniture(&mut self) -> usize {
        use brickloft_core::furniture::Kind;
        let (seed, paint) = (self.spec.furniture.seed, self.paint.clone());
        let mut forms = self.forms();
        let mut changed = 0;
        for (spec, colours, _) in forms.iter_mut().skip(1).filter(|f| f.0.form == Form::Furniture && f.0.furniture.kind != Kind::Bookcase) {
            (spec.furniture.seed, *colours) = (seed, paint.clone());
            changed += 1;
        }
        if changed > 0 {
            self.record();
            self.open(forms);
        }
        changed
    }

    /// Make the form a maze as one starts out: its usual size, plain
    /// walls, and a maze's own colours. The seed is kept, as a tree's is.
    ///
    /// The colours come with it because a maze is told its parts by
    /// colour: the strip that marks the way through is one of them.
    pub fn usual_maze(&mut self) {
        let s = &mut self.spec;
        s.maze = brickloft_core::maze::Maze { seed: s.maze.seed, ..brickloft_core::maze::Maze::default() };
        (s.stones, s.mosaic, s.stretch) = (None, None, DVec3::ONE);
        usual_sizes(Menu::Maze, s, |_| false);
        // (plain walls, so the colours of plain walls)
        self.paint = usual_paint(Menu::Maze, &self.spec).unwrap_or_default();
    }
}
