//! What the editor is editing: a form's spec, the handles that can be
//! dragged to change it, and the bricks last built from it.

use crate::paint::Paint;
use brickloft_core::curves::{ArchType, Circle};
use brickloft_core::blend::{Member, Piece};
use brickloft_core::shapes::CellBrick;
use brickloft_core::spec::{build, snap, BuildError, Built, Form, Spec};
use brickloft_core::progress::Progress;
use brickloft_core::DVec3;
use std::sync::Arc;

mod bricks;
pub use bricks::{Goes, Landing};
mod arch;
mod build;
mod handles;
mod history;
mod imported;
mod joins;
mod landscape;
mod plant;
mod search;
pub use arch::*;
use joins::*;
pub use landscape::*;
use plant::*;
use search::*;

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

/// The longest a span of a spline may be along its curve, in microbricks,
/// once a drag of one of its dots ends: a longer one is given dots along
/// it (see [`State::fill_spline`]), as the user asked on 2026-11-18. The
/// spline starts with its dots about 9 apart, and a span many times that
/// is a long sweep bent by its two ends alone, which no dot along it can
/// reshape. 24 is a little under three of those starting spans, so a
/// spline stretched to twice its starting size gains no dots, and one
/// stretched further gains one for each 24 microbricks. It is a fixed
/// length and not a share of the thickness: the dots are for shaping the
/// line, which a thicker band does not change.
pub const LONGEST_SPAN: f64 = 24.0;

/// How far every size slider goes as the editor starts (`State::max_size`),
/// in microbricks: what it always was. "Sliders go up to" may raise it to
/// what the core will build (`brickloft_core::spec::MAX_SPAN`), which was
/// 1000 itself until the user asked for taller trees (2026-11-18).
pub const USUAL_MAX_SIZE: f64 = 1000.0;

/// Which coordinate stays fixed while a handle is dragged. `Free` moves it
/// in the plane facing the camera.
#[derive(Clone, Copy, PartialEq)]
pub enum Lock {
    Free,
    Axis(usize),
}

#[derive(Clone, Copy, PartialEq)]
pub enum Cut {
    Whole,
    Dome,
    Segment,
}

/// What a brush does to grass's ground.
///
/// There were three: Push up, Push down and Flatten, the first two each
/// with an intensity set on a slider before the click. The user made the
/// two pushes one mode, which raises or lowers the ground by which way
/// the mouse is dragged. A touch is saved as it was: its height, positive
/// to raise and negative to lower, is the amount Push up and Push down
/// kept there, so no save changes.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Action {
    /// A touch made at height 0 where the grass is clicked, and raised
    /// or lowered there as far as the mouse is dragged up or down (see
    /// [`State::held_touch`]).
    Elevation,
    /// A touch that brings the ground to the height it has where it was
    /// clicked.
    Flatten,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Brush {
    pub range: f64,
    pub action: Action,
    /// whether a touch does all it does out to a narrow band at its edge (see `brickloft_core::tree::Sculpt`)
    pub sharp: bool,
}

/// What an added point of grass says of a flattening touch in the place
/// its range and amount are kept in: any number but 0 would do, and this
/// one is still not 0 after a form is shrunk for the coarsest brick size
/// and snapped to half cells (see `brickloft_core::spec::tree_lay`).
pub use brickloft_core::spec::FLATTENS;
/// And what it says of a touch with a sharp edge, added to that.
pub use brickloft_core::spec::SHARP;

impl Brush {
    /// What a touch made with this brush is kept as, in the place an
    /// added point keeps how far it was pulled: its range, what it does
    /// (see [`FLATTENS`]), and `level`: for Elevation how far it raises
    /// the ground (below 0, lowers it), for Flatten the height it
    /// flattens to. A raising touch is kept as Push up kept one, and a
    /// lowering one as Push down did.
    pub fn touch(&self, level: f64) -> DVec3 {
        let edge = if self.sharp { SHARP } else { 0.0 };
        match self.action {
            Action::Elevation => DVec3::new(self.range, edge, level),
            Action::Flatten => DVec3::new(self.range, edge + FLATTENS, level),
        }
    }

    /// Whether an added point of grass is a touch that flattens.
    pub fn flattens(by: DVec3) -> bool {
        by.y % SHARP != 0.0
    }
}

/// One leg of a flight of the camera: where it ends up, what it is looking
/// at when it gets there, and how long it takes over it. No time at all is
/// a jump.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Leg {
    pub to: [f64; 3],
    pub look_at: [f64; 3],
    pub seconds: f64,
}

/// The cells a build occupies: its low corner and its high one.
pub type Bounds = ([i32; 3], [i32; 3]);

fn bounds_of(built: &Built) -> Option<Bounds> {
    bricks_box(&built.bricks)
}

/// The box some bricks fill, in cells; `None` for no bricks. (`Standing`
/// worked it out again for itself.)
fn bricks_box(bricks: &[CellBrick]) -> Option<Bounds> {
    let lo = |i: usize| bricks.iter().map(|b| b.min[i]).min();
    let hi = |i: usize| bricks.iter().map(|b| b.min[i] + b.ext[i]).max();
    (!bricks.is_empty()).then(|| ([0, 1, 2].map(|i| lo(i).unwrap()), [0, 1, 2].map(|i| hi(i).unwrap())))
}

/// How far `place` is from `at`, in units, for a message: "3 units along x
/// and 2 up".
fn describe_off(place: [i32; 3], at: [i32; 3]) -> String {
    let names = ["along x", "along y", "up"];
    let parts: Vec<String> = (0..3).filter(|k| place[*k] != at[*k]).map(|k| format!("{} unit{} {}", (place[k] - at[k]).abs(), if (place[k] - at[k]).abs() == 1 { "" } else { "s" }, names[k])).collect();
    parts.join(" and ")
}

/// A form in the workspace that is not the one being edited: what it is,
/// how it is coloured, and the bricks last built from it.
pub struct Item {
    pub spec: Spec,
    pub paint: Paint,
    /// where it stands, in units
    pub place: [i32; 3],
    pub built: Built,
    pub bounds: Option<Bounds>,
    /// whether it is picked, with the form being edited, to be copied
    pub picked: bool,
    /// whether its bricks are still to be built: it was set down with none, to be built behind the window (see [`State::build_owed`])
    pub owed: bool,
}

impl Item {
    /// What to call it in the list.
    pub fn name(&self) -> &'static str {
        Menu::of(self.spec.form).name()
    }
}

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
fn editor_spec() -> Spec {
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

/// What a form's faces are made of, as the panel's Texture list offers
/// it: nothing but brick, the stepping stones, a mosaic of a style (its
/// number in `brickloft_core::pattern::STYLES`), hedge (an arch's or a
/// maze's walls) or glass.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Texture {
    None,
    Stones,
    Mosaic(usize),
    Hedge,
    Glass,
}

/// What choosing a texture changed of the form besides the texture
/// itself, as (what it was, what it was set to), for leaving the texture
/// to put back (see [`State::set_texture`]): Hedge raises Thickness and
/// Depth to what a hedge can be and grows the Plant form's hedge; Glass
/// raises Thickness, or a circle's Depth, to stand the frame proud of the
/// pane, and a ring's Fill is ticked, since a ring takes no glass.
///
/// Kept in the editor's state and not in the save. It is a way back from
/// a choice just made, as undo is, and undo is not saved either: a form
/// opened from a save is the form it is, and what it was before a texture
/// was chosen on it some other day is not a part of it. Saved, it would be
/// a field of every form's text that says nothing about what is built,
/// written by the editor alone, and read back to change sizes the player
/// may have long since thought of as the form's own.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Raised {
    /// the texture chosen, whose leaving puts these back
    pub texture: Texture,
    pub thick: Option<(f64, f64)>,
    pub depth: Option<(i32, i32)>,
    pub fill: Option<(bool, bool)>,
    pub tree: Option<(brickloft_core::tree::Tree, brickloft_core::tree::Tree)>,
}

impl Raised {
    fn new(texture: Texture) -> Raised {
        Raised { texture, thick: None, depth: None, fill: None, tree: None }
    }

    /// Whether choosing the texture changed nothing else of the form.
    fn nothing(&self) -> bool {
        self.thick.is_none() && self.depth.is_none() && self.fill.is_none() && self.tree.is_none()
    }

    /// Put each value back to what it was before the texture was chosen,
    /// where it is still what the texture set it to. One the player has
    /// changed since is theirs, and is kept: put back, a hedge arch made
    /// thicker by hand would go thin again on being made brick.
    fn put_back(&self, spec: &mut Spec) {
        fn back<T: PartialEq + Copy>(slot: Option<(T, T)>, value: &mut T) {
            if let Some((was, _)) = slot.filter(|(_, set)| *value == *set) {
                *value = was;
            }
        }
        back(self.thick, &mut spec.thick);
        back(self.depth, &mut spec.depth);
        back(self.fill, &mut spec.fill);
        back(self.tree, &mut spec.tree);
    }
}

/// `(was, now)` where the two differ: a change to put back.
fn changed_from<T: PartialEq>(was: T, now: T) -> Option<(T, T)> {
    (was != now).then_some((was, now))
}

/// The texture a form that is not laid out is built in, as the name its
/// colours go by: `glass` or `stained glass` (a sphere's, an arch's, a
/// box's, a circle's or a spline's), `hedge` (an arch's alone), `stepping
/// stones`, a mosaic's style, or `None` for plain brick.
pub fn texture_of(form: Menu, spec: &Spec) -> Option<&'static str> {
    brickloft_core::glass::glazed(spec).then(|| crate::paint::glass_texture(spec)).or((spec.hedge && form == Menu::Arch).then_some("hedge")).or(spec.stones.map(|_| "stepping stones")).or(spec.mosaic.map(|laid| brickloft_core::pattern::STYLES[laid.style.min(brickloft_core::pattern::STYLES.len() - 1)].name))
}

/// The colours a form takes on becoming what `now` is, from what it `was`
/// (`None` for a form just added) and coloured `paint`; `None` keeps the
/// colours it has.
///
/// One order of cases for the panel's Form list, MCP's `add_form` and
/// `update_form` alike. They each had their own, and disagreed: a cube
/// given a mosaic through `update_form` kept its one colour, in which the
/// mosaic does not show, where `add_form` gave it the mosaic's. A form
/// laid out comes in its parts' colours when it becomes one, or a maze
/// when its walls change, or a mesh when it is another mesh; any other
/// form in its texture's when it is given one. A form that stops being
/// laid out, still in its parts' colours, goes back to the plain colour,
/// and so does one whose texture is taken off, still in one of that
/// texture's sets, as the panel has always done: a tree's colours are for
/// a tree's parts, and laid on a cube they paint it all its trunk's brown.
/// Colours given by whoever made the change win over all of these, and
/// are the caller's to apply.
pub fn own_paint(was: Option<&Spec>, now: &Spec, paint: &Paint) -> Option<Paint> {
    let form = Menu::of(now.form);
    let before = was.map(|was| Menu::of(was.form));
    let new_form = before != Some(form);
    // (whether the texture of a kind is new to it: added, or another style)
    let newly = |of: fn(&Spec) -> Option<usize>| of(now).is_some() && was.map_or(true, |was| of(was) != of(now));
    match form {
        Menu::Plant | Menu::Landscape | Menu::Furniture | Menu::Pillar => new_form.then(|| usual_paint(form, now)).flatten(),
        Menu::Bricks => None,
        Menu::Maze => (new_form || was.is_some_and(|was| crate::paint::maze_texture(was) != crate::paint::maze_texture(now))).then(|| usual_paint(form, now)).flatten(),
        // (a mesh with no colours of its own is in the plain colour)
        Menu::Imported => (new_form || was.is_some_and(|was| (&was.import.name, was.import.colours) != (&now.import.name, now.import.colours))).then(|| usual_paint(form, now).unwrap_or_default()),
        Menu::Arch | Menu::Circle | Menu::Spline | Menu::Sphere | Menu::Revolve | Menu::Pyramid | Menu::Cube => {
            // (glass of another kind is a new texture: plain glass's two colours and stained glass's nine are for different parts)
            if newly(|s| brickloft_core::glass::glazed(s).then(|| s.glass.is_some_and(|g| g.stained()) as usize)) || newly(|s| s.hedged().then_some(0)) || newly(|s| s.stones.map(|_| 0)) || newly(|s| s.mosaic.map(|laid| laid.style)) {
                usual_paint(form, now)
            } else if paint.mode != crate::paint::Mode::Pattern {
                None
            } else if new_form && before.is_some_and(Menu::laid_out) {
                Some(Paint::default())
            } else {
                // (a texture taken off, the form still in one of its sets and not in colours of the user's own)
                let gone = was.zip(before).and_then(|(was, before)| texture_of(before, was)).filter(|_| texture_of(form, now).is_none());
                match gone {
                    Some(texture) if crate::paint::palettes(texture).iter().any(|set| paint.colours == *set) => Some(Paint::default()),
                    // Glass taken off a form in colours of the player's own:
                    // the colours are kept, as any texture's are, but made
                    // solid. A pane's alpha is glass's alone, and on brick
                    // it drew a plain form half see-through (the user,
                    // 2026-11-20). Kept and not put back to the plain
                    // colour, since they are the player's choice; solid, so
                    // that leaving Glass always leaves no glass.
                    Some("glass" | "stained glass") if paint.colours.iter().any(|c| c[3] != 255) => Some(Paint { colours: paint.colours.iter().map(|c| [c[0], c[1], c[2], 255]).collect(), ..paint.clone() }),
                    _ => None,
                }
            }
        }
    }
}

/// Give a plant that lies along a line (a hedge, reeds) the points
/// of the line it starts on, three in a row along x, and any other plant
/// its one point. Returns whether it lies along a line. See
/// [`State::lay_tree`], which is this and the drag lock that goes with it.
fn lay_line(spec: &mut Spec) -> bool {
    use brickloft_core::tree::{Kind, Tree};
    let kind = spec.tree.kind;
    let at = spec.points.first().copied().unwrap_or(cell(0.0, 0.0, 0.0));
    let along = Tree::lies_along(kind);
    if along {
        if spec.points.len() < 2 {
            // (as long as its stretch says, as MCP gives it; else three times its thickness)
            let long = if spec.stretch.x > 1.0 { spec.radius * spec.stretch.x } else { (spec.radius * brickloft_core::tree::HEDGE_LENGTH).round() };
            spec.points = vec![at - DVec3::X * long.round(), at, at + DVec3::X * long.round()];
        }
    } else {
        spec.points.truncate(1);
        // (a cherry keeps it: it is whether its fallen petals lie under it)
        if kind != Kind::Cherry {
            spec.closed = false;
        }
    }
    // Only a lawn has added points, the touches of its brush: no plant
    // has any. (They once bent a hedge's or reeds' line. Added points
    // were taken off every form but the lawn, because they gave bad
    // results everywhere else, and a save of another form with any is
    // refused.)
    spec.pulls.clear();
    // (but a plant in a pot, whose width is a stretch of its depth)
    if brickloft_core::tree::usual_box(kind).is_none() {
        spec.stretch = DVec3::ONE;
    }
    along
}

/// A brick of the workspace: the brick, its colour (`None` for the player's
/// own in the game), and which form it belongs to (0 is the one being
/// edited, then the others in order).
pub type Painted = (CellBrick, Option<crate::paint::Rgba>, usize, [i32; 3]);

/// How a brick of form `form` in `colour` is drawn if it is drawn seen
/// through: its colour, with how solid it is drawn (of 255) in place of
/// its alpha. `None` for a brick drawn solid. `waters` is
/// [`State::waters`].
///
/// A brick whose colour is less than opaque is seen through, whatever its
/// form, as solid as its alpha's step of the game's glass is drawn (see
/// `paint::drawn_alpha`). The user asked for colours with alpha
/// (2026-11-18), and a glazed form's panes, which were seen through by the
/// form's Transparency, are now seen through by their colour's alpha, as
/// any brick is. A brick of opaque colour is seen through only if it is a
/// pond's water.
pub fn seen_through(waters: &[Option<(crate::paint::Rgba, u8)>], colour: Option<crate::paint::Rgba>, form: usize) -> Option<crate::paint::Rgba> {
    if let Some([r, g, b, alpha]) = colour.filter(|c| c[3] < crate::paint::OPAQUE) {
        return Some([r, g, b, crate::paint::drawn_alpha(alpha)]);
    }
    waters.get(form).copied().flatten().filter(|water| Some(water.0) == colour).map(|([r, g, b, _], solid)| [r, g, b, solid])
}

/// A form with how it is coloured and where it stands in the workspace.
///
/// Where it stands is in game units, two to a cell, and is no part of the
/// form: a form is fitted on its own cells, and moving it moves those cells
/// with it. Moving its points instead, as was done at first, refitted it at
/// every step, could only go a whole cell at a time, and changed its bricks
/// whenever a point crossed from a cell's middle to its edge.
pub type Placed = (Spec, Paint, [i32; 3]);

/// Something in the view that can be dragged.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Handle {
    /// moves the whole form
    Move,
    /// moves the whole form along x, y or z alone: one of its three arrows
    Slide(usize),
    /// A touch of the brush on a lawn's ground, made with Alt + click
    /// (see [`State::add_pull`]). Grass alone has them: points added to
    /// any other form with Alt + click, which pulled it out of shape, were
    /// removed because they gave bad results everywhere else.
    Pull(usize),
    /// one of the three rings, which turn the form's own grid about x, y or z
    Spin(usize),
    /// a control point
    Point(usize),
    /// pulls a circle, sphere or torus wider or narrower
    Radius,
    /// pulls an arch's crown up or down
    Rise,
    /// One side of a cube, which it moves in or out: 0 and 1 are its low
    /// and its high side along x, 2 and 3 along y, 4 and 5 along z.
    Side(usize),
    /// the bricks picked in a Bricks form, moved together (see `state::bricks`)
    Bricks,
    /// One side of the brick being resized in a Bricks form, numbered as a
    /// cube's sides are: shown only where the game resizes the brick.
    Face(usize),
}

/// A build under way on another thread: what it is of, when it began, which
/// form it was begun for, and where its answer will come. Also how far it
/// has got, for its progress bar, and when it began by the editor's clock
/// (`crate::now_ms`), which the bar goes by: `started` is by whatever clock
/// the caller of `refresh_behind` gives, which a test gives as 0.
struct Behind {
    of: Spec,
    started: f64,
    loaded: u64,
    answer: std::sync::mpsc::Receiver<Result<Built, BuildError>>,
    progress: Arc<Progress>,
    began_ms: f64,
}

/// A build of one of the forms not being edited, under way on another
/// thread: what it is of, where its answer will come, and how far it has
/// got.
struct Owed {
    of: Spec,
    answer: std::sync::mpsc::Receiver<Result<Built, BuildError>>,
    progress: Arc<Progress>,
}

/// A mesh file being read on another thread (see [`State::drop_mesh`]):
/// its name, whether it is to be added as a new form, where the mesh will
/// come, and its progress bar.
#[cfg(not(target_arch = "wasm32"))]
struct Opening {
    file: String,
    add: bool,
    answer: std::sync::mpsc::Receiver<Result<OpenedMesh, brickloft_core::mesh::MeshError>>,
    progress: Arc<Progress>,
    began_ms: f64,
}

/// A mesh file read and kept (see `crate::import`): the mesh, the name it
/// is kept under, which way is up in it, and whether it looks made by a
/// network from a picture.
type OpenedMesh = (Arc<brickloft_core::mesh::Mesh>, String, brickloft_core::mesh::Up, bool);

/// Something a button writes out, done on another thread (see
/// [`State::chore`]): what it is called on its bar, when it began, how far
/// it has got, where what there is to say of it will come, and what its
/// Cancel is.
#[cfg(not(target_arch = "wasm32"))]
struct Chore {
    name: String,
    began_ms: f64,
    progress: Arc<Progress>,
    answer: std::sync::mpsc::Receiver<String>,
    cancel: crate::jobs::Cancel,
}

/// A join being put together on another thread (see `State::pieces`):
/// what it is put together from, where its answer will come, the answer
/// once it has come, and its progress bar.
#[cfg(not(target_arch = "wasm32"))]
struct Joining {
    key: Vec<JoinKey>,
    answer: std::sync::mpsc::Receiver<Vec<Piece>>,
    ready: Option<Vec<Piece>>,
    progress: Arc<Progress>,
    began_ms: f64,
}

/// The forms set down without bricks being built behind the window, as
/// one job with one bar (see [`State::build_owed`]): how far they have
/// got together, when the first was begun, and how many there were then.
struct Planting {
    progress: Arc<Progress>,
    began_ms: f64,
    total: usize,
}

/// Start building `spec` on another thread, reporting to a progress bar,
/// and say where its answer will come. A build that is cancelled sends no
/// answer (see `brickloft_core::progress::run`); one whose window has gone
/// by the time it is done has nobody to tell.
#[cfg(not(target_arch = "wasm32"))]
fn build_elsewhere(spec: Spec, measured: bool) -> (std::sync::mpsc::Receiver<Result<Built, BuildError>>, Arc<Progress>) {
    let (answer_to, answer) = std::sync::mpsc::channel();
    let progress = Progress::new();
    let theirs = progress.clone();
    std::thread::spawn(move || {
        let start = crate::now_ms();
        if let Ok(built) = brickloft_core::progress::run(&theirs, || brickloft_core::spec::try_build(&spec, measured, brickloft_core::par::Threads::available())) {
            // (what the build took on its own thread, for a frame's timing: see `timing`)
            crate::timing::note("build", crate::now_ms() - start);
            let _ = answer_to.send(built);
        }
    });
    (answer, progress)
}

/// What a form is called on its progress bar: "the oak", "the sphere".
fn named(spec: &Spec) -> String {
    match spec.form {
        Form::Tree => format!("the {}", brickloft_core::tree::KINDS.iter().find(|(kind, _)| *kind == spec.tree.kind).map_or("plant", |(_, word)| word).replace('_', " ")),
        Form::Imported => "the mesh".into(),
        Form::Bricks => "the placed bricks".into(),
        form => format!("the {}", form.facts().word),
    }
}

/// How many forms' bricks are set aside when a change takes the forms
/// out of the workspace, and how many bricks between them (see
/// `State::restore`): a landscape's plants at their most.
const SPARE_FORMS: usize = 48;
const SPARE_BRICKS: usize = 600_000;

/// What the first of a plant's `weights` is if Randomize set the plant
/// down (see [`State::randomize_lawn`]). A plant has no other use for
/// its weights, which are a Bézier curve's.
pub const MADE: f64 = 7_164_101.0;

/// What was made by one Randomize, to be told (see [`State::randomize_lawn`]).
#[derive(Clone, Debug, PartialEq)]
pub struct Made {
    pub seed: u64,
    pub touches: usize,
    pub ponds: usize,
    /// how far the water falls, in microbricks; `None` if the patch has no room for a fall
    pub fall: Option<i32>,
    /// which try at the fall this was, from 0
    pub tries: u32,
    /// each plant: its kind, where it stands in the workspace (units), its height and its spread
    pub plants: Vec<(brickloft_core::tree::Kind, [i32; 3], f64, f64)>,
    /// how many plants of the last Randomize were taken away
    pub replaced: usize,
}

/// A build that took longer than this, in milliseconds, has the next one of
/// its form made on another thread (see [`State::refresh_behind`]): three
/// frames or so, past which a wait shows as a stutter.
pub const SLOW_BUILD_MS: f64 = 50.0;

/// Half the longest side a mesh is opened at, in microbricks: 48 long, a
/// little over a player's height in the game, which shows most models'
/// shape and is quick to fit. It is made larger from there.
pub const USUAL_MESH_RADIUS: f64 = 24.0;

/// The radius a pillar starts at: 24 across, thick enough for every
/// order's capital and for flutes (see `brickloft_core::pillar::built_as`
/// and `flutes`), and 168 to 240 tall at the orders' own heights.
pub const USUAL_PILLAR_RADIUS: f64 = 12.0;

pub struct State {
    pub spec: Spec,
    pub form: Menu,
    pub arch: usize,
    /// Whether the Spline entry is in its Bézier mode, a curve pulled
    /// towards its points (see [`SPLINES`]), kept beside the menu as the
    /// arch type is.
    pub pulled: bool,
    pub lock: Lock,
    /// where the form being edited stands in the workspace, in units
    pub place: [i32; 3],
    /// the point of the form being edited that a drag has hold of, while it
    /// is being moved
    pub grab: Option<DVec3>,
    pub cut: Cut,
    /// a segment's two heights, relative to the sphere's centre
    pub segment: (f64, f64),
    /// snap handles to half cells (single game units) instead of whole cells
    pub fine_snap: bool,
    pub built: Built,
    pub build_ms: f64,
    pub problem: Option<String>,
    /// Why the form's order (a pillar's, or an arch's column's) was made a
    /// simpler one than chosen, which it is now set to (see
    /// `brickloft_core::spec::settle_orders`), and the width and order it
    /// was said for: shown while both are as they were, so that it does
    /// not vanish the frame after the setting changed, and goes once the
    /// player changes either. A note of glass's (see
    /// `brickloft_core::glass::settle`) carries [`State::glass_key`] as
    /// well, and is shown while the form's size and its glass's kind and
    /// subject are as they were.
    pub fallback: Option<(String, f64, Option<brickloft_core::pillar::Order>, Option<String>)>,
    /// A landscape as last built: how far it grew past its dots, how deep
    /// the brush digs it before Max depth holds it up (see
    /// `brickloft_core::grass::Ground::grown` and `dug`), and how far from
    /// each of its points its edge is, where its dot is shown (see
    /// [`State::grown_out`]). Noted once a build, and not asked of the lawn
    /// as the dots are drawn, each frame: asked while the lawn was being
    /// built again behind the window, it was built a second time on the
    /// window's thread, which nothing was kept for (see
    /// `brickloft_core::grass::kept::with`). `None` for any other form, or
    /// one not yet built.
    reach: Option<(f64, f64, Vec<DVec3>)>,
    /// what `reach` was noted for: the spec built from, and whether it was built without a problem
    reach_from: Option<(Option<Spec>, bool)>,
    /// where the last report went, or why it could not be made
    pub report_note: String,
    /// A notice to be read, as its heading and its text: shown over the view
    /// until dismissed.
    pub alert: Option<(&'static str, String)>,
    /// a saved form the player has asked to delete, as its folder and its
    /// name: asked about over the view, and deleted only on a yes
    pub deleting: Option<(String, String)>,
    /// Whether Claude may drive the editor (see `mcp`): off until the player
    /// switches it on, and off again each time the program starts.
    pub claude_on: bool,
    /// where the editor is listening for Claude, or why it is not
    pub claude_note: String,
    /// The port it listens on, once switched on: 7878 unless the program
    /// was started with another (see `launch`), and the port taken once
    /// it has listened on any free one (port 0).
    pub claude_port: u16,
    /// Whether the panel explains a setting when the pointer rests on it,
    /// and shows its "?". Remembered on this computer (see `settings`),
    /// and set from there when the program starts; on to begin with.
    pub tooltips: bool,
    /// where the camera is and which way it looks (a direction of length
    /// one), in microbricks of the world: kept current by the frame loop,
    /// which owns the camera, for whoever asks from outside it
    pub camera_at: ([f64; 3], [f64; 3]),
    /// The plant kinds chosen in the Plant form during this run, the last
    /// last: a change of category takes the kind last used in it. Not
    /// saved (docs/plan/plants.md §1.2).
    pub last_plants: Vec<brickloft_core::tree::Kind>,
    /// The legs of a flight the camera has been sent on, flown by the frame
    /// loop one after another.
    pub flight: std::collections::VecDeque<Leg>,
    /// something done, said for a few seconds over the view: the words, and
    /// when they were first shown (by the panel's clock, once it has shown them)
    pub toast: Option<(String, Option<f64>)>,
    /// recording the window as a GIF: its settings, and the recording under way (see `gif`)
    #[cfg(not(target_arch = "wasm32"))]
    pub gif: crate::gif::Controls,
    /// how the form being edited is coloured
    pub paint: Paint,
    /// the workspace's other forms; the one being edited is the fields above
    pub others: Vec<Item>,
    /// Counts changes to what is in view that are not a rebuild of the form
    /// being edited (colours, forms added, removed or swapped), so the view
    /// knows to redraw.
    pub scene: u64,
    /// whether opening a saved form adds it to the workspace or replaces
    /// the form being edited
    pub open_adds: bool,
    /// where the panel ends, in screen points: a saved form dragged past it
    /// is being dropped on the view
    pub panel_right: f32,
    /// where the bar of bricks to place ends, in screen points down from
    /// the top: the view is what lies right of the panel and below the bar
    pub view_top: f32,
    /// what is typed in the brick bar's search box: only bricks whose name
    /// holds it are shown there (see `palette::matches`)
    pub brick_search: String,
    /// whether the rulers are drawn
    pub show_ruler: bool,
    /// whether the arrows that move a grid, and the rings that turn it,
    /// are drawn and can be taken hold of: each on its own, since either
    /// can be in the way of the form it stands in the middle of
    pub show_arrows: bool,
    pub show_rings: bool,
    /// whether the form's dots are drawn and can be dragged: off for a
    /// picture of the bricks alone
    pub show_dots: bool,
    /// How far every slider for a size goes: [`USUAL_MAX_SIZE`] unless the
    /// user sets it otherwise, from 20 up to as far as the core will build
    /// (`brickloft_core::spec::MAX_SPAN`). It began at 60 to keep an even
    /// slider fine enough for small forms; the sliders are logarithmic now,
    /// which does that at any reach. The dots are dragged as far
    /// ([`State::handle_limit`]).
    pub max_size: f64,
    /// "Most cells in one form": the most cells a form may span at the
    /// brick size it is built at, given to every build the editor makes
    /// ([`fitted`]). A setting of this computer, kept with the
    /// tooltip switch (see `settings`), and never in a save: the same form
    /// may be built on a computer with more memory or less.
    pub most_cells: i64,
    /// Asked by the build failure's popup to bring the setting above into
    /// view and put the cursor in it, the next time the panel is drawn.
    pub show_most_cells: bool,
    /// The build failure to be read, shown over the view until dismissed
    /// (see [`State::settle_failure`]).
    pub failure: Option<Failure>,
    /// The words of the last failure shown, so that a failure is shown
    /// once and not again until it changes or the form is built.
    failure_shown: Option<String>,
    /// Why the form being edited could not be built, as the failure the
    /// core said it was, with the words it was put in: the popup gives its
    /// advice by which failure it was, never by its words. Kept with its
    /// words so that it is read only while [`State::problem`] is still
    /// those words, and not after something else has set the problem.
    failed: Option<(String, BuildError)>,
    /// The panel's count of the form's bricks by shape, and the build it
    /// was counted for (see [`State::brick_tally`]).
    tally: Option<(TallyKey, String)>,
    /// the box of cells the bricks occupy, low corner and high, for the rulers
    pub bounds: Option<Bounds>,
    /// How far below the form's lowest brick the floor is drawn, in
    /// microbricks. Only a matter of the view: it changes nothing that is built.
    pub floor_gap: f64,
    /// after each drag, move what was dragged to the best fit nearby
    pub auto_best: bool,
    /// The brush grass's ground is shaped with (see
    /// `brickloft_core::tree::Sculpt`): how far it reaches and what it
    /// does. Alt + click touches the ground with it.
    pub brush: Brush,
    /// A touch of Elevation just made, while the mouse button is still
    /// down: its number, and how far above its foot the grass was clicked.
    /// It is raised or lowered by how far the cursor has risen or fallen
    /// from there, and starts at 0 (see `drag_alone`). Forgotten when the
    /// button is let go (`lib.rs`): after that the touch is dragged by its
    /// dot, which stands at its height.
    pub held_touch: Option<(usize, f64)>,
    /// A touch of the brush being dragged up or down: its number, the
    /// place the drag is measured from, and its height there (see
    /// `drag_alone`). Kept from the drag's first movement to the button's
    /// letting go, so that a drag goes by the hand's whole travel and not
    /// by the touch's height as it changes.
    pub touch_anchor: Option<(usize, DVec3, f64)>,
    /// The camera's up, as the window last drew it: which way is up the
    /// screen, for a touch of the brush dragged up or down (see
    /// `raised_by`). The world's up until the window says otherwise.
    pub camera_up: DVec3,
    /// What the texture last chosen changed of the form being edited, to
    /// put back when it is left (see [`Raised`]). Forgotten when another
    /// form is edited, or the form is started again.
    pub raised: Option<Raised>,
    /// Why a landscape's ground changed colour: the colours were the
    /// player's own, and a change of climate made them the climate's (see
    /// `paint::climate_colours`), with the climate it was said for: shown
    /// under the Climate list while the climate is still that one.
    pub climate_note: Option<(brickloft_core::grass::land::Climate, String)>,
    /// Why a landscape's River width is not what was asked, with the width
    /// it was set to: a plated style builds its rivers no narrower than
    /// [`brickloft_core::grass::PLATE_RIVER`] (see [`plates_river`]). Shown
    /// under River width while it is still that width in a plated style.
    pub river_note: Option<(i32, String)>,
    /// Why a landscape's Shore width is not what was asked, with the width
    /// it was set to: a plated style's is whole studs (see
    /// `brickloft_core::grass::settings`). Shown under Shore width while it
    /// is still that width in a plated style.
    pub shore_note: Option<(i32, String)>,
    /// which touch of the brush the panel's sliders are changing, if any: the one last made or dragged
    pub touched: Option<usize>,
    /// what the last best-fit search did
    pub best_note: String,
    /// a best-fit search not yet finished
    search: Option<Search>,
    /// saving: the folder chosen, the name typed, a new folder's name typed,
    /// and what the last save or open came to
    pub folder: String,
    pub save_name: String,
    pub new_folder: String,
    pub store_note: String,
    /// the folders and the chosen folder's forms, read when they may have
    /// changed and not on every frame
    pub folders: Vec<String>,
    pub forms: Vec<String>,
    built_from: Option<Spec>,
    /// whether a dot, a form or a slider is being dragged this frame
    pub busy: bool,
    /// whether Ctrl is held while the grass brush is held down: the touch
    /// is then a stroke, made again wherever the cursor goes
    pub lift: bool,
    /// Whether Ctrl is held during a drag. A form moved then comes to rest
    /// on top of or beside the forms in its way, and is not joined to them.
    /// Without it a form goes where it is dragged, into other forms if that
    /// is where, and is joined to them by a smooth union (see
    /// [`SMOOTH_BLEND`]). The user asked for joining to be the usual and
    /// stacking the asked-for (2026-11-18).
    pub stack: bool,
    /// The bricks picked in a Bricks form being edited, by their number in
    /// it, the one last picked last (it is the one resized). Not part of
    /// the form: undo and a save leave it out, as they leave out which form
    /// is picked.
    pub selected: Vec<usize>,
    /// where a brick carried from the palette over the view would land, drawn there as it is carried (see `State::carry_brick`)
    pub carried: Option<Landing>,
    /// the colour bricks from the palette are placed in, and the picked are painted
    pub brick_colour: crate::paint::Rgba,
    /// A side of a brick being pulled (see `State::resize_brick`).
    resize_from: Option<bricks::Pull>,
    /// Bricks the last paste left out, by name, and the number of each:
    /// shown in the panel until another paste (see `missing`).
    pub left_out: Vec<(String, usize)>,
    /// the blend of the form being edited, and whether it is taken away
    /// from the forms it joins, when the view was last told of them: a
    /// change of either builds nothing (see `refresh`)
    blend_shown: (Option<f64>, bool),
    /// The bricks of the workspace's joined forms as last put together,
    /// with what they were put together from (see `pieces`).
    joins: std::cell::RefCell<Option<(Vec<JoinKey>, std::rc::Rc<Vec<Piece>>)>>,
    /// a join being put together behind the window (see `pieces`)
    #[cfg(not(target_arch = "wasm32"))]
    joining: std::cell::RefCell<Option<Joining>>,
    /// Whether a form is being dragged about the view just now. Joined
    /// forms are then drawn each with its own bricks, uncut, and are put
    /// together when it is let go (see [`State::painted`]).
    pub moving: bool,
    /// a build of the form being edited under way on another thread (see [`State::refresh_behind`])
    behind: Option<Behind>,
    /// How long, in milliseconds, work handed to another thread is waited
    /// for before it is left to come behind the window, with a progress
    /// bar: a build of a form that has been quick to build (see
    /// [`State::refresh_behind`]), and a mesh file dropped on the window
    /// ([`State::drop_mesh`]). The window sets it to [`SLOW_BUILD_MS`]. A
    /// state made anywhere else waits a minute, which is for every build
    /// in practice, so that a test sees after one call what the work done
    /// here would have left.
    pub patience_ms: f64,
    /// a build of one of the other forms under way on another thread (see [`State::build_owed`])
    owed: Option<Owed>,
    /// the forms set down without bricks being built, as one job (see [`State::jobs`])
    planting: Option<Planting>,
    /// The workspace just after a Randomize set its plants down, while
    /// they are being built: Cancel takes the Randomize back if nothing
    /// has changed since (see [`State::cancel`]).
    randomized: Option<Snapshot>,
    /// The form being edited as the bricks on screen show it: what it
    /// was, how it was coloured and where it stood when they were built.
    /// Cancelling a build puts it back to this (see [`State::cancel`]).
    shown: Option<Placed>,
    /// a mesh file being read behind the window (see [`State::drop_mesh`])
    #[cfg(not(target_arch = "wasm32"))]
    opening: Option<Opening>,
    /// a report or a copy being written behind the window (see [`State::chore`])
    #[cfg(not(target_arch = "wasm32"))]
    chores: Vec<Chore>,
    /// the bricks of forms the last change took out of the workspace, each with what it was built from (see `restore`)
    spare: Vec<(Spec, Built, Option<Bounds>)>,
    /// how many times another form has been made the one being edited: a
    /// build begun for one form is not an answer for the next
    loaded: u64,
    /// how much of a dragged dot's movement the dots near it share, 0 to 1
    pub follow: f64,
    /// a ring being dragged: the angle round it where it was taken hold of,
    /// and the grid's angle then
    spin_from: Option<(f64, [f64; 4], DVec3, DVec3)>,
    /// the workspace as it was before each change, oldest first, and after
    /// each change undone, for Ctrl+Z and Ctrl+Y
    undone: Vec<Snapshot>,
    redone: Vec<Snapshot>,
    /// the workspace as last noted by [`State::record`]
    noted: Snapshot,
}

/// Everything in the workspace that an edit can change: each form and how it
/// is coloured, the one being edited first. Bricks are not kept; they are
/// built again from the form, which keeps a long history small.
type Snapshot = Vec<Placed>;

/// What a join was put together from: each form, where it stands, and
/// enough of its bricks to tell a build from the one before it.
type JoinKey = (Spec, [i32; 3], usize, bool);
/// What a form's drawn bricks depend on (see [`State::drawn_from`]): how it
/// is described and coloured, where it stands, whether it is picked, and
/// how many bricks it was built of and how; and, while forms are joined,
/// the number of the workspace's last change. Last, for the form being
/// edited, the form its bricks were built from (`State::built_from`).
///
/// That last is for a form built behind the window. Its bricks change a
/// frame or more after the form does, and the view had drawn the old
/// bricks for the new form by then; when the new ones came the form was
/// the same and, after a move or a resize, so was the number of bricks,
/// and they were not drawn until the next change. A brick moved in a
/// large paste stayed where it had been (found 2026-11-18, looking into
/// the user's report of bricks placed and not seen).
pub type DrawnFrom = (Spec, Paint, [i32; 3], bool, usize, bool, Option<u64>, Option<Spec>);

/// How far along the line through `from` in direction `a` the ray from
/// `origin` along `dir` comes nearest it; `None` if the ray runs along the
/// line or meets it implausibly far off. Both directions are of length one.
/// How far a touch of the lawn's brush is raised by a drag from `anchor`
/// to where the cursor's ray now is (from `origin` along `dir`), the camera
/// looking along `view` with `up` its own up: by the cursor's travel up the
/// screen, measured in the plane through `anchor` that faces the camera,
/// and divided by how far up the screen a step straight up goes there.
///
/// The user, 2026-11-20: "When the camera is looking straight down,
/// dragging down raises the land rather than lowering it." The touch was
/// raised to the point of its upright line nearest the cursor's ray, which
/// has the dot follow the cursor where the camera looks across the ground.
/// Looking down, the upright line is seen end on: what is seen of it, in
/// perspective, runs out from the middle of the view, so below the middle
/// a drag down the screen went up it. Measured up the screen, a drag down
/// lowers the ground in every view. Where an upright step is foreshortened
/// to under half its length (a view more than 60 degrees below level), the
/// travel is divided by a half and no less: the step goes as far as the
/// hand does, or twice as far, and the ground is never flung by the small
/// movements of a nearly end-on line, which the line's own nearest point
/// was.
///
/// In a view across the ground this is the line's nearest point, as the
/// dot followed it before, to within the perspective across the dot's
/// height; there the dot still sits under the cursor.
fn raised_by(anchor: DVec3, origin: DVec3, dir: DVec3, view: DVec3, up: DVec3) -> Option<f64> {
    let facing = view.normalize_or_zero();
    // (the camera's up, square to the way it looks: its screen's upward)
    let screen_up = (up - facing * up.dot(facing)).normalize_or_zero();
    let across = dir.dot(facing);
    if screen_up == DVec3::ZERO || across.abs() < 1e-9 {
        return None;
    }
    let t = (anchor - origin).dot(facing) / across;
    // (behind the eye, or as far off as a drag in a plane is never flung)
    if t <= 0.0 || t > 4.0 * (anchor - origin).length().max(15.0) {
        return None;
    }
    let travel = (origin + dir * t - anchor).dot(screen_up);
    Some(travel / DVec3::Z.dot(screen_up).max(LEAST_UPRIGHT))
}

/// The least an upright step is taken to go up the screen, for every step
/// of its own length: see [`raised_by`].
const LEAST_UPRIGHT: f64 = 0.5;

fn along_line(from: DVec3, a: DVec3, origin: DVec3, dir: DVec3) -> Option<f64> {
    // the nearest points of two lines: https://en.wikipedia.org/wiki/Skew_lines#Nearest_points
    let (w, b) = (from - origin, a.dot(dir));
    let across = 1.0 - b * b;
    if across < 1e-4 {
        return None;
    }
    let t = (b * dir.dot(w) - a.dot(w)) / across;
    // as for a drag in a plane: never flung to the horizon
    (t.abs() <= 4.0 * w.length().max(15.0)).then_some(t)
}

/// A grid that is not turned: see `brickloft_core::spec::Spec::grid`.
pub const LEVEL: [f64; 4] = [0.0, 0.0, 0.0, 1.0];

/// The turn that is `first` and then `then`, as quaternions (x, y, z, w).
/// <https://en.wikipedia.org/wiki/Quaternion#Hamilton_product>
fn turns(first: [f64; 4], then: [f64; 4]) -> [f64; 4] {
    let (a, b) = (then, first);
    let q = [a[3] * b[0] + a[0] * b[3] + a[1] * b[2] - a[2] * b[1], a[3] * b[1] - a[0] * b[2] + a[1] * b[3] + a[2] * b[0], a[3] * b[2] + a[0] * b[1] - a[1] * b[0] + a[2] * b[3], a[3] * b[3] - a[0] * b[0] - a[1] * b[1] - a[2] * b[2]];
    let length = q.iter().map(|v| v * v).sum::<f64>().sqrt();
    q.map(|v| v / length)
}

/// A turn by `angle` radians about x, y or z.
fn about(axis: usize, angle: f64) -> [f64; 4] {
    let mut q = [0.0, 0.0, 0.0, (angle / 2.0).cos()];
    q[axis] = (angle / 2.0).sin();
    q
}

/// A direction turned by a quaternion; with `back`, turned the other way.
pub fn turned_way(q: [f64; 4], v: DVec3, back: bool) -> DVec3 {
    let u = DVec3::new(q[0], q[1], q[2]) * if back { -1.0 } else { 1.0 };
    // https://en.wikipedia.org/wiki/Quaternions_and_spatial_rotation#Using_quaternions_as_rotations
    v + 2.0 * u.cross(u.cross(v) + v * q[3])
}

/// Which way a plant grows, as its bricks are built: the axis its own up
/// lies along, and whether up is towards that axis's low end. `None` for
/// a form that is no plant.
///
/// A plant's blend or stripes run up it, the one way that suits a thing
/// that grows (see `panel::colours`). They were laid along z whatever the
/// plant, which is up only for a plant standing as it grew: a tree given a
/// quarter turn onto its side was banded across its trunk, and one flipped
/// top to bottom had its foot's colour at its crown.
///
/// A build is mirrored first, where the form is flipped, and then given
/// its quarter turns (`brickloft_core::spec::build_with`). So the plant's
/// up is z, the other way if it is flipped along z, and then wherever the
/// turn takes z.
pub fn grows_along(spec: &Spec) -> Option<(usize, bool)> {
    if spec.form != Form::Tree {
        return None;
    }
    let turn = brickloft_core::shapes::ORIENT[(spec.turned % 24) as usize];
    // (the turn takes the brick's axis `perm[i]` to the world's axis `i`, the other way round if bit `i` of `neg` is set)
    let axis = (0..3).find(|i| turn.perm[*i] == 2)?;
    Some((axis, (turn.neg >> axis & 1 == 1) != spec.flip[2]))
}

/// Whether a form's grid is at an angle, and so not the world's.
pub fn on_own_grid(spec: &Spec) -> bool {
    spec.grid != LEVEL
}

/// What a form's own bricks depend on: its spec less where its grid
/// stands and at what angle, which grid it is, and what it is joined to
/// and how (a join is other bricks, put together in `pieces`).
///
/// The key every cache of a form's bricks is kept under: what was built
/// (`built_from`), a build behind the window, a plant owed its bricks, the
/// bricks `restore` keeps, and the last mesh built (`import::built`). It
/// was written out at each, and `restore`'s copy left `carve` in where
/// `rebuild` took it out, so a form cut out of another never matched and
/// was built again after every undo, redo, open and change from MCP.
pub(crate) fn as_fitted(spec: &Spec) -> Spec {
    Spec { grid: LEVEL, grid_at: [0.0; 3], on_grid: 0, blend: None, carve: false, ..spec.clone() }
}

/// [`as_fitted`], held to `most` cells ([`State::most_cells`]): what every
/// build the editor makes is built from.
///
/// The limit is put on here, where a form is built, and not on the forms
/// the workspace keeps: those come from saves, the clipboard, MCP and
/// undo, each with the usual limit, and a workspace that kept the setting
/// in some forms and not others would count every form put in it as a
/// change. Being part of the key every cache of bricks is kept under, a
/// change of the setting builds the form being edited again at once, so
/// that one refused under a lower limit is built under a higher one; the
/// others' bricks are kept until each is next built or put back.
pub(crate) fn fitted(most: i64, spec: &Spec) -> Spec {
    Spec { most_cells: most, ..as_fitted(spec) }
}

/// What the panel's count of bricks by shape was counted from: the spec
/// the bricks were built from, how many there are, and whether they were
/// measured. A build is the same bricks each time from the same spec, so
/// these tell one build from another without reading its bricks.
type TallyKey = (Option<Spec>, usize, bool);

/// A build that failed, as the popup over the view says it: what failed,
/// why, with its numbers, and what to do about it.
#[derive(Clone, Debug, PartialEq)]
pub struct Failure {
    /// the heading: "The oak was not built"
    pub title: String,
    /// why, with the numbers
    pub why: String,
    /// what to do about it
    pub what_to_do: String,
    /// whether raising (or lowering) "Most cells in one form" is the fix,
    /// for a button that goes to it
    pub settings: bool,
}

impl Failure {
    /// The popup for `failed` (in words, `said`) of the form `spec`.
    pub fn of(spec: &Spec, failed: Option<&BuildError>, said: &str, most: i64) -> Failure {
        use brickloft_core::mesh::{Count, MeshError};
        use brickloft_core::spec::grouped;
        let name = named(spec);
        let title = format!("{} was not built", capitalised(&name));
        // (a plant is made smaller by its height and spread; anything else by its size)
        let smaller = if spec.form == Form::Tree { "Lower its height or spread" } else { "Make it smaller" };
        let too_many = |cells: u64| Failure {
            title: title.clone(),
            why: format!("At its brick size, {name} would need {} cells; the most allowed in one form is {}.", grouped(cells.min(i64::MAX as u64) as i64), grouped(most)),
            what_to_do: format!("{smaller}, or set a larger Brick size, or raise \"Most cells in one form\" at the top of the panel. A higher limit can use a lot of memory and time: about 3 bytes a cell."),
            settings: true,
        };
        match failed {
            Some(BuildError::TooLarge { cells, .. }) => too_many((*cells).max(0) as u64),
            Some(BuildError::Mesh(MeshError::TooMany { what: Count::Cells, found, .. })) => too_many(*found),
            Some(BuildError::OutOfMemory { cells, bytes }) => Failure {
                title,
                why: format!("{} would need about {} MB for its {} cells, more than this computer would give.", capitalised(&name), grouped(bytes.div_ceil(1_000_000) as i64), grouped(*cells)),
                what_to_do: format!("{smaller}, or set a larger Brick size. Lowering \"Most cells in one form\" at the top of the panel has forms this large refused before they are begun."),
                settings: true,
            },
            _ => Failure { title, why: format!("{}.", capitalised(said.trim_end_matches('.'))), what_to_do: "Change the setting it names, or press Ctrl+Z to take back the last change. The view keeps the last bricks that could be built.".into(), settings: false },
        }
    }
}

/// `text` with its first letter a capital: "the oak" at the start of a sentence.
fn capitalised(text: &str) -> String {
    let mut chars = text.chars();
    chars.next().map_or(String::new(), |first| first.to_uppercase().chain(chars).collect())
}

/// The number a join is told a form's grid by: every level grid is the
/// world's one grid, whatever its number, and a grid at an angle is its own.
fn join_grid(spec: &Spec) -> u32 {
    if on_own_grid(spec) { spec.on_grid + 1 } else { 0 }
}

/// Where a point of a form's grid is in the world: turned by the grid's
/// angle, then moved to where the grid is.
pub fn out_of_grid(spec: &Spec, p: DVec3) -> DVec3 {
    DVec3::from_array(spec.grid_at) + turned_way(spec.grid, p, false)
}

/// The reverse: where a point of the world is in a form's grid.
pub fn into_grid(spec: &Spec, p: DVec3) -> DVec3 {
    turned_way(spec.grid, p - DVec3::from_array(spec.grid_at), true)
}

/// How long the arrows and how wide the rings are, as a share of the way
/// from the middle of a grid's forms to their furthest side: a tenth, so
/// that they mark the middle of what they move without covering it. It was
/// 0.6 and then a quarter, each found to bury the form, and then a slider,
/// which only asked the user to find the size that should have been chosen.
pub const GIZMO: f64 = 0.1;

/// A plane whose normal is this near square to the line of sight (as the
/// cosine of the angle between them) is seen too nearly edge on to drag in:
/// see `State::drag_alone`.
const EDGE_ON: f64 = 0.3;

/// How far from a dragged dot others go with it, in microbricks: three
/// times the reach every form's added points started with, which is what
/// it was measured in while every form took added points. They were
/// removed from every form but grass, whose touches neither follow nor
/// are followed, so the reach is a length of its own now.
const FOLLOW_REACH: f64 = 24.0;

/// The blend a form starts at when it is moved or grown into another, in
/// microbricks along each (see `brickloft_core::blend`): a rounded join
/// that can be seen, where 0 was a sharp crease that looked like two forms
/// pushed together, and well under the 6 at most, which swallows a small
/// form's detail into the fillet.
pub const SMOOTH_BLEND: f64 = 2.0;

/// How many changes can be undone. Each is a few hundred bytes.
const HISTORY: usize = 200;

/// Centre of the cell with these whole coordinates.
fn cell(x: f64, y: f64, z: f64) -> DVec3 {
    DVec3::new(x + 0.5, y + 0.5, z + 0.5)
}

impl State {
    pub fn new() -> State {
        let mut state = State {
            spec: editor_spec(),
            form: Menu::Arch,
            arch: 0,
            pulled: false,
            lock: Lock::Free,
            place: [0; 3],
            grab: None,
            cut: Cut::Whole,
            segment: (2.0, 6.0),
            fine_snap: false,
            built: Built::default(),
            build_ms: 0.0,
            problem: None,
            fallback: None,
            reach: None,
            reach_from: None,
            report_note: String::new(),
            alert: None,
            deleting: None,
            claude_on: false,
            tooltips: true,
            claude_note: String::new(),
            claude_port: crate::launch::PORT,
            camera_at: ([0.0; 3], [1.0, 0.0, 0.0]),
            last_plants: Vec::new(),
            flight: std::collections::VecDeque::new(),
            toast: None,
            #[cfg(not(target_arch = "wasm32"))]
            gif: crate::gif::Controls::default(),
            paint: Paint::default(),
            others: Vec::new(),
            scene: 0,
            open_adds: false,
            panel_right: 0.0,
            view_top: 0.0,
            brick_search: String::new(),
            show_ruler: true,
            show_arrows: true,
            show_rings: true,
            show_dots: true,
            max_size: USUAL_MAX_SIZE,
            most_cells: brickloft_core::spec::USUAL_MOST_CELLS,
            show_most_cells: false,
            failure: None,
            failure_shown: None,
            failed: None,
            tally: None,
            bounds: None,
            floor_gap: 0.0,
            auto_best: false,
            brush: Brush { range: 24.0, action: Action::Elevation, sharp: false },
            held_touch: None,
            touch_anchor: None,
            camera_up: DVec3::Z,
            raised: None,
            climate_note: None,
            river_note: None,
            shore_note: None,
            touched: None,
            best_note: String::new(),
            search: None,
            folder: crate::store::STARTER_FOLDERS[0].to_string(),
            save_name: String::new(),
            new_folder: String::new(),
            store_note: String::new(),
            folders: Vec::new(),
            forms: Vec::new(),
            built_from: None,
            busy: false,
            lift: false,
            stack: false,
            selected: Vec::new(),
            carried: None,
            brick_colour: crate::paint::UNPAINTED,
            resize_from: None,
            left_out: Vec::new(),
            blend_shown: (None, false),
            joins: std::cell::RefCell::new(None),
            #[cfg(not(target_arch = "wasm32"))]
            joining: std::cell::RefCell::new(None),
            moving: false,
            behind: None,
            patience_ms: 60_000.0,
            owed: None,
            planting: None,
            randomized: None,
            shown: None,
            #[cfg(not(target_arch = "wasm32"))]
            opening: None,
            #[cfg(not(target_arch = "wasm32"))]
            chores: Vec::new(),
            spare: Vec::new(),
            loaded: 0,
            follow: 0.5,
            spin_from: None,
            undone: Vec::new(),
            redone: Vec::new(),
            noted: Vec::new(),
        };
        state.preset();
        // (The saved forms are not listed here but by the window, before its
        // first frame: see `lib::run_form`. Tests make a `State` by the
        // hundred, and each one listed a folder in the user's home.)
        state
    }

    /// Read the folders and the chosen folder's forms again.
    pub fn list_saved(&mut self) {
        self.folders = crate::store::folders();
        self.forms = crate::store::forms(&self.folder);
    }

    /// The form being edited, as an item to set aside.
    /// The form being edited as one of the others. If its bricks are not
    /// yet those of what it now is (a build of it was under way behind the
    /// window), it keeps the bricks it has and is owed new ones, which are
    /// built behind the window as a landscape's plants are (see
    /// [`State::build_owed`]).
    fn as_item(&self) -> Item {
        let owed = self.built_from.as_ref() != Some(&fitted(self.most_cells, &self.full_spec()));
        Item { spec: self.full_spec(), paint: self.paint.clone(), place: self.place, built: self.built.clone(), bounds: self.bounds, picked: false, owed }
    }

    /// Make `item` the form being edited, with the bricks it already has.
    fn take_item(&mut self, item: Item) {
        // (what its bricks were built from: the form as it was set down, which its spec as edited here may not be where its legs' ground has moved since, see `State::full_spec`)
        let wanted = fitted(self.most_cells, &item.spec);
        self.load_spec(item.spec);
        self.paint = item.paint;
        // (what a texture changed of the form edited before is not this form's to put back)
        self.raised = None;
        self.place = item.place;
        self.built = item.built;
        self.bounds = item.bounds;
        self.problem = None;
        // its bricks are current: nothing to rebuild until it is changed
        // (unless it has none yet, and was waiting its turn to be built: then it is built as the form being edited is)
        self.built_from = (!item.owed).then_some(wanted);
        self.note_reach();
        self.scene += 1;
    }

    /// Edit another of the workspace's forms; the one being edited takes its place.
    pub fn activate(&mut self, other: usize) {
        if other < self.others.len() {
            self.catch_up();
            let mine = self.as_item();
            let item = std::mem::replace(&mut self.others[other], mine);
            self.take_item(item);
            // choosing one form to edit is choosing it alone
            self.others.iter_mut().for_each(|o| o.picked = false);
        }
    }

    /// Pick another form to be copied along with the one being edited, or
    /// let it go if it is picked already: Shift + click.
    pub fn toggle_pick(&mut self, other: usize) {
        if let Some(item) = self.others.get_mut(other) {
            item.picked = !item.picked;
            self.scene += 1;
        }
    }

    /// Pick every form: Ctrl + A.
    pub fn pick_all(&mut self) {
        self.others.iter_mut().for_each(|o| o.picked = true);
        self.scene += 1;
    }

    /// Which forms are picked, the one being edited first; it always is.
    pub fn picked(&self) -> Vec<bool> {
        std::iter::once(true).chain(self.others.iter().map(|o| o.picked)).collect()
    }

    /// What Ctrl + C copies: the bricks and forms that are picked, the form
    /// being edited among them, numbered among themselves.
    ///
    /// It was the whole workspace, which made copying one form out of
    /// several a matter of removing the others first.
    pub fn copied(&self) -> (Vec<Painted>, Vec<Placed>) {
        let picked = self.picked();
        // each picked form's number among the picked
        let numbers: Vec<Option<usize>> = picked.iter().scan(0, |next, p| Some(p.then(|| std::mem::replace(next, *next + 1)))).collect();
        let mut bricks: Vec<Painted> = self.painted_whole().into_iter().filter_map(|(cell, colour, form, place)| numbers[form].map(|n| (cell, colour, n, place))).collect();
        let mut forms: Vec<Placed> = self.forms().into_iter().zip(&picked).filter(|(_, p)| **p).map(|(f, _)| f).collect();
        // Bricks picked in a Bricks form are copied alone, without the rest of their form, to be pasted as a form of their own.
        let chosen = self.selection();
        if !chosen.is_empty() {
            let all = &self.spec.bricks;
            forms[0].0.bricks = std::sync::Arc::new(chosen.iter().map(|&n| all[n]).collect());
            let mut n = 0;
            bricks.retain(|b| b.2 != 0 || { n += 1; chosen.contains(&(n - 1)) });
        }
        (bricks, forms)
    }

    /// Add a form to the workspace and edit it. It is set down clear of the
    /// forms already there, to their +x side, so that nothing is hidden.
    pub fn add_form(&mut self, spec: Spec) {
        self.add_form_at(spec, None);
    }

    /// [`State::add_form`], standing at `place` if one is given.
    pub(crate) fn add_form_at(&mut self, spec: Spec, place: Option<[i32; 3]>) {
        // the far side of everything there, in units
        let taken = self.others.iter().filter_map(|i| i.bounds.map(|b| 2 * b.1[0] + i.place[0])).chain(self.bounds.map(|b| 2 * b.1[0] + self.place[0])).max();
        // (built once, here: to find where it goes, and to be the bricks it has until its first build as the form being edited)
        //
        // But a mesh, which may take seconds: where it goes is known from
        // its box without a brick being laid, and it is built behind the
        // window once it is the form being edited (see `load_spec`).
        let mesh_low = spec.import.mesh.as_ref().filter(|_| spec.form == Form::Imported).zip(spec.points.first()).map(|(mesh, middle)| (middle.x - 2.0 * spec.radius * mesh.half.x).round() as i32);
        let made = (spec.form != Form::Imported).then(|| build(&fitted(self.most_cells, &spec)));
        let whole = matches!(made, Some(Ok(_)));
        let fresh = made.and_then(Result::ok).unwrap_or_default();
        let beside = match (taken, bounds_of(&fresh).map(|(lo, _)| lo[0]).or(mesh_low)) {
            // four microbricks of air between them
            (Some(right), Some(low)) => [right + 8 - 2 * low, 0, 0],
            _ => [0; 3],
        };
        self.catch_up();
        let mine = self.as_item();
        self.others.push(mine);
        let asked = fitted(self.most_cells, &spec);
        self.load_spec(spec);
        self.paint = Paint::default();
        self.place = place.unwrap_or(beside);
        // Its own bricks from the start: the bricks in hand were the last
        // form's, and were drawn as the new one until it was built. They
        // are its build, unless taking the form on changed it (a hedge
        // given its line): it was built a second time at the next frame,
        // which made a pasted tree three times its usual size take 1.6
        // seconds and not 0.8. (A mesh is not built here at all, and a
        // form that could not be built is built again, to say why.)
        let wanted = fitted(self.most_cells, &self.full_spec());
        self.built_from = (whole && wanted == asked).then_some(wanted);
        self.bounds = bounds_of(&fresh);
        self.built = fresh;
        // (and joined to what it was set down in, as a build at the next frame would have joined it: see `rebuild`)
        if self.built_from.is_some() {
            self.join_where_touching([0; 3], false);
            self.note_shown();
        }
        self.scene += 1;
    }

    /// The furthest a handle may be dragged from the origin, and the largest
    /// a radius or rise may be dragged to, in microbricks: as far as the
    /// sliders go (`max_size`), so a dot reaches what a slider does. It was
    /// a fixed 400 while the sliders reached 1000. Held to half of what the
    /// core will build (`brickloft_core::spec::MAX_SPAN`), so that two dots
    /// dragged to opposite ends are still a form it builds.
    pub fn handle_limit(&self) -> f64 {
        self.max_size.clamp(1.0, brickloft_core::spec::MAX_SPAN / 2.0)
    }

    /// Make the form being edited larger or smaller by `cells` of radius,
    /// if it is one with a single size all round: a circle, a sphere, a
    /// pyramid or a cube (which keeps its proportions as nearly as whole
    /// microbricks allow). Returns whether it is. By whole cells, so that a
    /// radius that ends on the lattice still does.
    pub fn resize(&mut self, cells: f64) -> bool {
        let round = match self.form {
            Menu::Circle | Menu::Sphere | Menu::Pyramid | Menu::Cube | Menu::Plant | Menu::Landscape | Menu::Furniture | Menu::Maze | Menu::Pillar | Menu::Imported => true,
            // (a curve through points, or a profile, has no one size: its points are its size; placed bricks are resized one by one)
            Menu::Arch | Menu::Spline | Menu::Revolve | Menu::Bricks => false,
        };
        if round {
            self.spec.radius = (self.spec.radius + cells).clamp(0.5, self.handle_limit());
        }
        round
    }

    /// Where the form being edited stands, in cells: what to add to a point
    /// of the form to find it in the workspace.
    pub fn standing(&self) -> DVec3 {
        DVec3::new(self.place[0] as f64, self.place[1] as f64, self.place[2] as f64) / 2.0
    }

    /// Every form in the workspace with its colouring, the one being edited first.
    pub fn forms(&self) -> Vec<Placed> {
        self.snapshot()
    }

    /// Take the form being edited out of the workspace. The last one stays.
    pub fn remove_active(&mut self) {
        if let Some(item) = self.others.pop() {
            self.take_item(item);
        }
    }

    /// The bricks of every form that is taken away from the forms it is
    /// joined to (`Spec::carve`), with which form each belongs to and where
    /// it stands. None of them is built, so none is among `painted`: the
    /// view draws them as glass, so that the form can be seen and taken
    /// hold of, and nothing else is given them.
    pub fn ghosts(&self) -> Vec<(CellBrick, usize, [i32; 3])> {
        let forms = std::iter::once((&self.built, self.place, &self.spec)).chain(self.others.iter().map(|i| (&i.built, i.place, &i.spec)));
        forms.enumerate().filter(|(_, form)| brickloft_core::blend::carves(form.2)).flat_map(|(n, (built, place, _))| built.bricks.iter().map(move |b| (*b, n, place))).collect()
    }

    /// The workspace's bricks before they are coloured: each form's own,
    /// and where joined forms meet, the join fitted afresh
    /// (`brickloft_core::blend`).
    ///
    /// Kept from one call to the next, and put together again only when a
    /// form, its bricks, its place or its blend has changed. `painted` is
    /// called whenever anything in view changes, a colour or a pick
    /// included, and a join is a few milliseconds of fitting that none of
    /// those alter.
    // (the browser puts a join together here, and waits for nothing)
    #[cfg_attr(target_arch = "wasm32", allow(unused_variables))]
    fn pieces(&self, forms: &[(&Built, &Paint, Option<Bounds>, [i32; 3], &Spec)], patience_ms: f64) -> std::rc::Rc<Vec<Piece>> {
        // (less than `as_fitted` strips: the blend and the cut change the join, and so does which grid)
        let key: Vec<JoinKey> = forms.iter().map(|(built, _, _, place, spec)| (Spec { grid: LEVEL, grid_at: [0.0; 3], on_grid: join_grid(spec), ..(*spec).clone() }, *place, built.bricks.len(), built.unmeasured)).collect();
        if let Some((from, pieces)) = &*self.joins.borrow() {
            if *from == key {
                return pieces.clone();
            }
        }
        // Placed bricks join nothing and nothing joins them, so a Bricks
        // form is left out of the union and its bricks come back as they
        // are. The union takes every brick on the cells it is built on, and
        // a placed brick a unit off them as a unit lower than it stands
        // (see `Brick::cell`), which could cut a form beside it that it
        // only touches.
        let fitted: Vec<usize> = (0..forms.len()).filter(|&n| forms[n].4.form != Form::Bricks).collect();
        let members: Vec<Member> = fitted.iter().map(|&n| forms[n]).map(|(built, _, _, place, spec)| Member { spec, built, place, grid: join_grid(spec) }).collect();
        // (forms joined are put together behind the window, and drawn apart until they have been: see `union_elsewhere`)
        #[cfg(not(target_arch = "wasm32"))]
        let joined = if members.iter().any(|m| m.spec.blend.is_some()) { self.union_elsewhere(&key, &members, patience_ms) } else { Some(brickloft_core::blend::union(&members)) };
        #[cfg(target_arch = "wasm32")]
        let joined = Some(brickloft_core::blend::union(&members));
        let Some(joined) = joined else {
            // Each form's own bricks, uncut, as a form being dragged is
            // drawn, but for one taken away from others, which is drawn as
            // glass (`ghosts`). Not kept: asked again once the join comes.
            let apart = forms.iter().enumerate().filter(|(_, form)| !brickloft_core::blend::carves(form.4)).flat_map(|(member, form)| form.0.bricks.iter().enumerate().map(move |(n, brick)| Piece { brick: *brick, member, from: Some(n), loose: false }));
            return std::rc::Rc::new(apart.collect());
        };
        let mut all: Vec<Piece> = joined.into_iter().map(|p| Piece { member: fitted[p.member], ..p }).collect();
        for (member, form) in forms.iter().enumerate().filter(|(_, form)| form.4.form == Form::Bricks) {
            all.extend(form.0.bricks.iter().enumerate().map(|(n, brick)| Piece { brick: *brick, member, from: Some(n), loose: false }));
        }
        let pieces = std::rc::Rc::new(all);
        *self.joins.borrow_mut() = Some((key, pieces.clone()));
        pieces
    }

    /// Every brick in the workspace, with its colour and its form.
    ///
    /// Forms joined (see `join_where_touching`) overlap, and the game refuses
    /// a brick whose box overlaps another's. They are made one build by
    /// `brickloft_core::blend::union`: fitted afresh where their surfaces
    /// meet, as a smooth union with the joined form's blend, and cut back
    /// to whole cells where blocks of them overlap. That is done there and
    /// not here because it needs the forms' distance functions, and tests
    /// and tools want it with no editor. What is left to do here is colour.
    ///
    /// A brick of a join takes the colour of the brick of its form that it
    /// is, was cut from or stands in place of. One the form had no brick
    /// for (the fillet itself) is coloured as a brick of the form standing
    /// there would be.
    /// For each form (the one being edited, then the others), the colour
    /// of its pond's water, which is drawn seen through, and how solid it
    /// is drawn, of 255; more solid if it is ice. `None` for a form with no
    /// pond. Told by colour and not by brick, since a brick of a join is
    /// not a brick of its form's build; a patch whose water has been given
    /// the very colour of its sand would have its sand seen through as
    /// well. It depends on a form's spec and paint alone, which are both in
    /// [`DrawnFrom`].
    ///
    /// Water is seen through by the form's rule and not by its colour's
    /// alpha, being written to the game as glass whatever its colour (see
    /// `brz`). Every other brick seen through, a glazed form's panes among
    /// them, is seen through by its alpha (see [`seen_through`]), which a
    /// water's colour given an alpha is too.
    pub fn waters(&self) -> Vec<Option<(crate::paint::Rgba, u8)>> {
        let spec = self.full_spec();
        std::iter::once((&self.paint, &spec)).chain(self.others.iter().map(|i| (&i.paint, &i.spec))).map(|(paint, spec)| {
            let pond = spec.form == Form::Landscape && paint.mode == crate::paint::Mode::Pattern;
            paint.shade(brickloft_core::tree::WATER).filter(|_| pond).map(|colour| (colour, if spec.grass.frozen { 190 } else { 105 }))
        }).collect()
    }

    pub fn painted(&self) -> Vec<Painted> {
        self.painted_waiting(self.patience_ms)
    }

    /// [`State::painted`] with every join put together, however long that
    /// takes: for bricks that are copied or saved, which must be the
    /// joined ones and not the forms drawn apart while a join is put
    /// together behind the window (see `union_elsewhere`).
    pub fn painted_whole(&self) -> Vec<Painted> {
        // (an hour: `Duration` holds no endless wait)
        self.painted_waiting(3_600_000.0)
    }

    /// [`State::painted`], waiting `patience_ms` for a join.
    fn painted_waiting(&self, patience_ms: f64) -> Vec<Painted> {
        let mut all = Vec::new();
        let spec = self.full_spec();
        let forms: Vec<(&Built, &Paint, Option<Bounds>, [i32; 3], &Spec)> = std::iter::once((&self.built, &self.paint, self.bounds, self.place, &spec)).chain(self.others.iter().map(|i| (&i.built, &i.paint, i.bounds, i.place, &i.spec))).collect();
        let colour_of = |form: usize, from: Option<usize>, brick: &CellBrick| {
            let (built, paint, bounds, _, spec) = forms[form];
            // (each placed brick is its own colour, and in the order it was built: see `brickloft_core::bricks::cells`)
            if spec.form == Form::Bricks {
                return from.and_then(|n| spec.bricks.get(n)).map(|b| b.colour);
            }
            let patterned = paint.mode == crate::paint::Mode::Pattern && built.shades.len() == built.bricks.len();
            let (lo, hi) = bounds.unwrap_or(([0; 3], [1; 3]));
            // (a plant's blend or stripes run up it, from its foot, however it has been turned)
            let (axis, back) = grows_along(spec).unwrap_or((paint.axis.min(2), false));
            match from {
                Some(n) if patterned => paint.shade(built.shades[n]),
                Some(n) => paint.colour_along(&built.bricks[n], lo, hi, axis, back),
                None => paint.colour_along(brick, lo, hi, axis, back),
            }
        };
        // Where a brick is drawn from, in units: its form's place, and for
        // a placed brick the unit it stands off the cells it is built on
        // (see `brickloft_core::bricks::Brick::odd`).
        let stands = |form: usize, from: Option<usize>| -> [i32; 3] {
            let (.., place, spec) = forms[form];
            let odd = from.filter(|_| spec.form == Form::Bricks).and_then(|n| spec.bricks.get(n)).map_or([0; 3], |b| b.odd());
            [0, 1, 2].map(|k| place[k] + odd[k])
        };
        // A brick of a blend or stripes cut where the colour changes along
        // it (see `Paint::cut_along`): each piece its own colour. Any other
        // brick whole, in `colour`.
        let cut = |form: usize, brick: &CellBrick, colour: Option<crate::paint::Rgba>| -> Vec<(CellBrick, Option<crate::paint::Rgba>)> {
            let (built, paint, bounds, _, spec) = forms[form];
            let patterned = paint.mode == crate::paint::Mode::Pattern && built.shades.len() == built.bricks.len();
            if patterned || !matches!(paint.mode, crate::paint::Mode::Blend | crate::paint::Mode::Stripes) {
                return vec![(*brick, colour)];
            }
            let (lo, hi) = bounds.unwrap_or(([0; 3], [1; 3]));
            let (axis, back) = grows_along(spec).unwrap_or((paint.axis.min(2), false));
            paint.cut_along(brick, lo, hi, axis, back)
        };
        // (nothing joined: every form's bricks are its own, and there is nothing to put together)
        //
        // Nor while a form is being dragged, unless one is cut out of
        // another, which is nothing without its cut. Putting joined forms
        // together is done for the whole of each, and every brick of both
        // was then given to the graphics card again: with a tree in a lawn,
        // a hundred thousand bricks for every step of the drag, and the
        // tree followed the hand in jerks. The forms overlap on screen
        // while they move, which is where they are, and are one build
        // again the moment the drag ends.
        if forms.iter().all(|form| form.4.blend.is_none()) || (self.moving && !forms.iter().any(|form| form.4.carve)) {
            for (form, (built, ..)) in forms.iter().enumerate() {
                for (n, brick) in built.bricks.iter().enumerate() {
                    let at = stands(form, Some(n));
                    all.extend(cut(form, brick, colour_of(form, Some(n), brick)).into_iter().map(|(piece, colour)| (piece, colour, form, at)));
                }
            }
            return all;
        }
        let pieces = self.pieces(&forms, patience_ms);
        for (form, (.., place, spec)) in forms.iter().enumerate() {
            // the single cells left of bricks that were cut, each with the number of its colour, to be joined up again
            let mut loose: Vec<(CellBrick, u8)> = Vec::new();
            let mut tones: Vec<Option<crate::paint::Rgba>> = Vec::new();
            for piece in pieces.iter().filter(|piece| piece.member == form) {
                let colour = colour_of(form, piece.from, &piece.brick);
                if !piece.loose {
                    let at = stands(form, piece.from);
                    all.extend(cut(form, &piece.brick, colour).into_iter().map(|(brick, colour)| (brick, colour, form, at)));
                    continue;
                }
                let tone = tones.iter().position(|known| *known == colour).unwrap_or_else(|| {
                    tones.push(colour);
                    tones.len() - 1
                });
                loose.push((piece.brick, (tone % 256) as u8));
            }
            // What is left of the cut bricks, joined into the largest
            // blocks of one colour. (Left as the rows they were found
            // in, a cube moved into a cube was a stack of single rows.
            // A form of more colours than a byte can number is not
            // joined: two colours would share a number.)
            let loose = if tones.len() <= 256 { brickloft_core::pattern::joined(loose, spec.max_ext.max(1)) } else { loose };
            all.extend(loose.into_iter().map(|(cell, tone)| (cell, tones[tone as usize], form, *place)));
        }
        all
    }

    /// Take on a saved form: its spec, and the menu choices that go with it.
    pub fn load_spec(&mut self, mut spec: Spec) {
        // (another form: a build begun for the last one is no answer for it)
        self.loaded += 1;
        // And it is built here and now the first time, however slow the
        // last form was. Built behind the window because a lawn had been
        // slow, a cube just added was drawn for a moment as the lawn's
        // bricks, which were still the bricks in hand: a second lawn
        // appeared beside the first and was sent to the graphics card
        // before the cube took its place.
        self.build_ms = 0.0;
        // a cube is never a round tube (see `brickloft_core::spec::Form::Cube`),
        // whatever the form it was made from left behind
        if spec.form == Form::Cube {
            spec.tube = false;
        }
        self.form = Menu::of(spec.form);
        // (the bricks picked were the last form's)
        (self.selected, self.resize_from) = (Vec::new(), None);
        if let Form::Arch(kind) = spec.form {
            self.arch = ARCHES.iter().position(|a| a.1 == kind).unwrap_or(0);
        }
        // (an arc through three points is not a Conic arch, which has three too: see `form_for`)
        if spec.form == Form::Arc && ARCHES[self.arch].1 == ArchType::Conic {
            self.arch = 0;
        }
        // (a Conic given its feet alone, as MCP may give one, is given its control: the same parabola, with a dot to drag)
        if spec.form == Form::Arch(ArchType::Conic) && spec.points.len() == 2 {
            retype_arch(&mut spec, 0, self.arch);
        }
        if self.form == Menu::Spline {
            self.pulled = spec.form == Form::Bezier;
        }
        (self.cut, self.segment) = match spec.cut {
            None => (Cut::Whole, self.segment),
            Some((_, hi)) if hi == f64::INFINITY => (Cut::Dome, self.segment),
            Some(ends) => (Cut::Segment, ends),
        };
        // A mesh is the exception to building the first time here and
        // now: it may take seconds, which is seconds of a window that does
        // not answer. Whoever loads one empties the bricks in hand where
        // they are another form's (see `restore` and `add_form_at`).
        if spec.form == Form::Imported {
            self.build_ms = 4.0 * SLOW_BUILD_MS;
        }
        self.spec = spec;
        // (a hedge given one point, as MCP may give one, is given its line)
        self.lay_tree();
    }

    /// Begin moving to the best fit within a cell of here.
    ///
    /// A form fits cleanly only where its surfaces fall on the grid: an arch
    /// whose radius comes to 8.3 has walls a third of a cell off every brick
    /// edge all the way round, and at radius 8 they sit exactly on them. Which
    /// values those are depends on the form's thickness and proportions, so
    /// they are searched for instead of worked out. Each tunable number in
    /// turn is tried a half and a whole cell either side and left at whichever
    /// fits best, and the round is repeated until nothing improves: a search
    /// of the neighbourhood one number at a time, which finds the nearest
    /// good fit and not some far better one elsewhere.
    ///
    /// `only` limits it to one handle's numbers (the one just dragged).
    ///
    /// The search is only begun here. It builds the form once for every value
    /// tried, a few dozen times in all, and a large form takes seconds to
    /// build: done in one go, the window stopped answering until it was over.
    /// So it is carried on a little each frame by [`State::search_for`], with
    /// [`State::search_progress`] to show how far it has got. A second thread
    /// would keep the view moving even during a single slow build, but the
    /// browser build has no threads to give it
    /// (<https://doc.rust-lang.org/rustc/platform-support/wasm32-unknown-unknown.html>),
    /// and two ways of running one search is more to go wrong than one.
    /// Give a spline that a drag has left with long spans the dots it
    /// needs: each span longer than [`LONGEST_SPAN`] along its curve gets
    /// dots on the curve itself, evenly along it, so that none is longer.
    /// The closing span of a closed loop counts too. Returns how many were
    /// added. No more are added than `spec::MOST_POINTS` allows, the
    /// longest spans first.
    ///
    /// Called when a drag of a dot ends, and not as it goes, so that dots do
    /// not appear under the pointer. The drag and its dots are one step to
    /// undo, since the step is noted once the mouse is let go. A dot added
    /// on a Catmull-Rom curve moves it a little, because each span bends by
    /// the dots either side of it; a test holds that to a cell. Not in the
    /// Bézier mode: there a dot added anywhere changes the whole curve,
    /// which passes through none of its dots, and keeping the shape would
    /// need the curve cut in two (de Casteljau) into curves the form does
    /// not hold. Nor from MCP, whose points are taken as given.
    pub fn fill_spline(&mut self) -> usize {
        if self.form != Menu::Spline || self.pulled {
            return 0;
        }
        let (points, closed) = (self.spec.points.clone(), self.spec.closed);
        let Ok(path) = brickloft_core::curves::catmull_rom(&points, closed) else { return 0 };
        // where each dot is on the curve, which passes through every one of them (and back through the first if closed)
        let mut at = Vec::new();
        let mut from = 0;
        for p in points.iter().chain(closed.then_some(&points[0])) {
            let Some(found) = (from..path.len()).find(|&i| path[i].distance(*p) < 1e-6) else { return 0 };
            at.push(found);
            from = found + 1;
        }
        // each span's length along the curve, and how many dots it is short of
        let long = |a: usize, b: usize| path[a..b].iter().zip(&path[a + 1..=b]).map(|(p, q)| p.distance(*q)).sum::<f64>();
        let mut wanted: Vec<(usize, usize)> = at.windows(2).enumerate().map(|(span, w)| (span, ((long(w[0], w[1]) / LONGEST_SPAN).ceil() as usize).saturating_sub(1))).collect();
        let room = brickloft_core::spec::MOST_POINTS.saturating_sub(points.len());
        // (the longest spans first, if there is not room for all)
        wanted.sort_by_key(|(span, n)| (std::cmp::Reverse(*n), *span));
        let mut left = room;
        for (_, n) in &mut wanted {
            *n = (*n).min(left);
            left -= *n;
        }
        wanted.sort_by_key(|(span, _)| *span);
        let on_grid = |v: f64| if self.fine_snap { snap(v) } else { v.floor() + 0.5 };
        let mut added = Vec::new();
        for (span, n) in wanted.into_iter().filter(|(_, n)| *n > 0) {
            let (a, b) = (at[span], at[span + 1]);
            let total = long(a, b);
            let (mut walked, mut i) = (0.0, a);
            for k in 1..=n {
                let goal = total * k as f64 / (n + 1) as f64;
                while i < b && walked + path[i].distance(path[i + 1]) < goal {
                    walked += path[i].distance(path[i + 1]);
                    i += 1;
                }
                let step = path[i].distance(path[i + 1]).max(1e-12);
                let p = path[i].lerp(path[i + 1], ((goal - walked) / step).clamp(0.0, 1.0));
                added.push((span, DVec3::new(on_grid(p.x), on_grid(p.y), on_grid(p.z))));
            }
        }
        // in after their span's first dot, the last first: so a span's own come out in order, and the places of the spans before still hold
        let count = added.len();
        for (span, p) in added.into_iter().rev() {
            self.spec.points.insert(span + 1, p);
            if self.spec.weights.len() > span + 1 {
                self.spec.weights.insert(span + 1, 1.0);
            }
        }
        count
    }

    /// Put the form back to how it starts out: its dots, every size and
    /// choice that shapes it, its texture (none, as every form that has the
    /// list starts) and its colours (the form's own, or the plain colour).
    /// How it is fitted is left alone.
    ///
    /// The texture and colours were left as they were (the user,
    /// 2026-11-20: Reset this form "must also reset the texture and the
    /// colours"): a glazed arch reset was still glass, and a reset form
    /// kept a mosaic's colours, so it never looked as a new one does.
    pub fn reset(&mut self) {
        let fresh = Spec::default();
        let s = &mut self.spec;
        (s.radius, s.thick, s.depth, s.stretch, s.plane) = (fresh.radius, fresh.thick, fresh.depth, fresh.stretch, fresh.plane);
        (s.protrude, s.flip, s.symmetric, s.pull_reach) = (fresh.protrude, fresh.flip, fresh.symmetric, fresh.pull_reach);
        (s.mirror, s.turned) = (fresh.mirror, fresh.turned);
        (s.glass, s.hedge, s.stones, s.mosaic) = (fresh.glass, fresh.hedge, fresh.stones, fresh.mosaic);
        s.maze.hedge = fresh.maze.hedge;
        self.arch = 0;
        self.segment = (2.0, 6.0);
        self.preset();
        // (after the form's own start, which gives a plant, a lawn or a maze its colours: the same, for those)
        self.paint = usual_paint(self.form, &self.full_spec()).unwrap_or_default();
    }

    /// The texture the form being edited is built in, as the Texture list
    /// has it: glass only on a form that is glazed, and hedge only on an
    /// arch or a maze.
    pub fn texture(&self) -> Texture {
        let s = &self.spec;
        let glazes = matches!(self.form, Menu::Arch | Menu::Cube | Menu::Sphere | Menu::Circle | Menu::Spline);
        let hedged = (self.form == Menu::Maze && s.maze.hedge) || (self.form == Menu::Arch && s.hedge);
        match (s.glass, s.stones, s.mosaic) {
            (Some(_), ..) if glazes => Texture::Glass,
            _ if hedged => Texture::Hedge,
            (_, Some(_), _) => Texture::Stones,
            (_, _, Some(laid)) => Texture::Mosaic(laid.style.min(brickloft_core::pattern::STYLES.len() - 1)),
            _ => Texture::None,
        }
    }

    /// Make the form being edited of the texture `to`, as the Texture list
    /// does: the form first goes back to how it was before the texture it
    /// leaves (see [`Raised`]), then takes the new texture as it starts out,
    /// and its colours become the new texture's (see [`own_paint`]).
    ///
    /// The user, 2026-11-20: "Switching from 'Hedge' Texture ... to another
    /// (different) Texture (including None) fails to revert the differences
    /// to the form that 'Hedge' makes": an arch made hedge and then brick
    /// stayed 6 by 6, the least a hedge can be. And the colours: "switching
    /// from 'Stained Glass' to 'Medallions' doesn't reset the colour palette
    /// so the medallions get stained glass semi-transparent colours". The
    /// list kept the colours whenever they were in none of the last
    /// texture's sets, and a stained arch's are in none of plain glass's.
    pub fn set_texture(&mut self, to: Texture) {
        use brickloft_core::tree::{Kind, Tree};
        let from = self.texture();
        if from == to {
            return;
        }
        let was = self.full_spec();
        if let Some(raised) = self.raised.take().filter(|r| r.texture == from) {
            raised.put_back(&mut self.spec);
        }
        let before = (self.spec.thick, self.spec.depth, self.spec.fill, self.spec.tree);
        let walls = self.form == Menu::Maze;
        let form = self.form;
        let s = &mut self.spec;
        // (cobbles start uneven: all alike, they are a grid of squares)
        let mosaic = |style: usize, stagger: i32| brickloft_core::pattern::Mosaic { style, stagger, uneven: if brickloft_core::pattern::STYLES[style].name == "cobblestone" { [60, 60] } else { [0; 2] }, ..brickloft_core::pattern::Mosaic::usual() };
        // (a hedge is grown as the Plant form's hedge starts out, not as whatever plant the form last was)
        let hedge_plant = Tree { seed: s.tree.seed, ..Tree::of(Kind::Hedge) };
        if walls {
            // a maze's walls: hedge or not, and a pattern or none (its bricks staggered by half, as a wall's are)
            s.maze.hedge = to == Texture::Hedge;
            s.stones = None;
            s.mosaic = if let Texture::Mosaic(style) = to { Some(mosaic(style, 50)) } else { None };
            // (a hedge is thicker than a wall need be, and no thinner than a hedge can be)
            if s.maze.hedge {
                s.thick = s.thick.max(brickloft_core::maze::USUAL_HEDGE);
                s.tree = hedge_plant;
            }
        } else {
            // An arch built as hedge: no thinner or less deep than a hedge
            // can be. (The solid is thickened to that when it is built in
            // any case; the sliders are moved so that they say what is
            // built.)
            s.hedge = to == Texture::Hedge;
            if s.hedge {
                let (thick, deep) = brickloft_core::spec::hedge_size(s);
                (s.thick, s.depth) = (thick, deep as i32);
                s.tree = hedge_plant;
            }
            // Glass, as it starts out. Its frame is the form's wall and its
            // panes a sheet at the middle of it, so a wall no thicker than
            // the pane leaves the frame flush with the glass: the slider is
            // moved up to the least that stands the frame proud on both
            // faces (4 on a sphere or an arch, whose panes are 2 thick; 3
            // on a box's, which are 1; and a circle's depth to 3, its pane
            // being 1 of them, which is also the least a round window is
            // built at).
            s.glass = (to == Texture::Glass).then_some(brickloft_core::glass::Glass::DEFAULT);
            if s.glass.is_some() {
                match form {
                    Menu::Cube => s.thick = s.thick.max(3.0),
                    Menu::Circle => s.depth = s.depth.max(brickloft_core::glass::LEAST_WINDOW),
                    _ => s.thick = s.thick.max(4.0),
                }
            }
            s.stones = (to == Texture::Stones).then_some(brickloft_core::pattern::Stones { size: 10.0, gap: 1.5, uneven: 0.5, seed: 1 });
            s.mosaic = if let Texture::Mosaic(style) = to { Some(mosaic(style, -1)) } else { None };
        }
        // (glass's own fallbacks, such as a ring's Fill ticked, made now, so that what they change is put back with the rest when the glass is left)
        if to == Texture::Glass {
            self.settle_orders();
        }
        let s = &self.spec;
        let raised = Raised { thick: changed_from(before.0, s.thick), depth: changed_from(before.1, s.depth), fill: changed_from(before.2, s.fill), tree: changed_from(before.3, s.tree), ..Raised::new(to) };
        self.raised = (!raised.nothing()).then_some(raised);
        // A texture comes in its own colours, alpha and all: see `own_paint`.
        if let Some(paint) = own_paint(Some(&was), &self.full_spec(), &self.paint) {
            self.paint = paint;
        }
    }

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
    fn preset_settings(&mut self) {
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

    /// How tall a pillar's pedestal is, and its column over it, in cells:
    /// the column's height asked for, or its order's own (see
    /// `brickloft_core::pillar::natural_height`); its pedestal a third of
    /// that, or none.
    pub fn pillar_height(&self) -> (f64, f64) {
        let pillar = &self.spec.pillar;
        let height = self.spec.rise.unwrap_or(brickloft_core::pillar::natural_height(pillar.order, pillar.base) * 2.0 * self.spec.radius).round().max(3.0);
        (if pillar.pedestal { (height / 3.0).round().max(2.0) } else { 0.0 }, height)
    }

    /// How tall a maze's walls stand, and how thick the floor under them is.
    pub fn maze_height(&self) -> (f64, f64) {
        (brickloft_core::maze::walls::height_of(&self.spec.maze, self.spec.rise), self.spec.maze.clamped().floor as f64)
    }

    /// Whether the form is an arch on its two feet alone, which has a kind
    /// and a height; with more points it is a curve through them.
    pub fn has_rise(&self) -> bool {
        self.form == Menu::Arch && self.spec.points.len() == 2
    }

}

impl State {

    /// The core's form for the menu's `menu`, with this form's points and
    /// arch type.
    pub fn form_for(&self, menu: Menu) -> Form {
        match menu {
            // An arch is its two feet; with a third point, the arc through
            // all three; with more, the smooth curve through them all.
            // (A Conic arch is its two feet and its control between them.)
            Menu::Arch => match self.spec.points.len() {
                0..=2 => Form::Arch(ARCHES[self.arch].1),
                3 if ARCHES[self.arch].1 == ArchType::Conic => Form::Arch(ArchType::Conic),
                3 => Form::Arc,
                _ => Form::Spline,
            },
            Menu::Circle => Form::Circle,
            Menu::Spline => if self.pulled { Form::Bezier } else { Form::Spline },
            Menu::Sphere => Form::Sphere,
            Menu::Revolve => Form::Revolve,
            Menu::Pyramid => Form::Pyramid,
            Menu::Cube => Form::Cube,
            Menu::Plant => Form::Tree,
            Menu::Landscape => Form::Landscape,
            Menu::Furniture => Form::Furniture,
            Menu::Maze => Form::Maze,
            Menu::Pillar => Form::Pillar,
            Menu::Imported => Form::Imported,
            Menu::Bricks => Form::Bricks,
        }
    }

    /// The spec with the menu's choices folded in.
    ///
    /// (`spec.form` itself is not kept in step with the menu: a change of
    /// form in the panel sets `form` and calls `preset`. So every caller
    /// that hands a form to the core and might read its `form` hands it
    /// this, and those that hand it `spec` read no `form` of it.)
    pub fn full_spec(&self) -> Spec {
        let mut s = self.spec.clone();
        s.form = self.form_for(self.form);
        if self.form == Menu::Cube {
            s.tube = false; // not offered for it, so never left on by the form before
        }
        // a curve through an arch's points is open, whatever a spline left behind; and so is a Bézier curve, which offers no Closed
        if (self.form == Menu::Arch && s.points.len() != 3) || s.form == Form::Bezier {
            s.closed = false;
        }
        // an arch's legs reach the floor the view draws under the other forms (see `floor::legs_ground`)
        if let (Some(legs), Menu::Arch) = (&mut s.legs, self.form) {
            legs.ground = self.legs_ground(None) - self.place[2] as f64 / 2.0 - if on_own_grid(&self.spec) { self.spec.grid_at[2] } else { 0.0 };
        }
        s.cut = match self.cut {
            Cut::Whole => None,
            // from the bottom face of the centre's cell, so the dome sits flat
            Cut::Dome => Some((-0.5, f64::INFINITY)),
            Cut::Segment => Some((self.segment.0.min(self.segment.1), self.segment.0.max(self.segment.1))),
        };
        s
    }

}

#[cfg(test)]
mod tests;

#[cfg(test)]
mod studs_tests {
    use super::*;
    use brickloft_core::grass::style::Style;

    /// A landscape of studded plates stands on the world's stud grid, a
    /// stud (10 units) across and a plate (4) up, to the nearest; any other
    /// form, and a landscape of blades, where it was put.
    #[test]
    fn a_plated_landscape_stands_on_the_studs() {
        let lawn = Spec { form: Form::Landscape, ..Spec::default() };
        let plates = Spec { grass: brickloft_core::grass::Grass { style: Style::Plates, ..lawn.grass }, ..lawn.clone() };
        assert_eq!(on_studs(&plates, [14, -16, 7]), [10, -20, 8]);
        assert_eq!(on_studs(&plates, [20, 30, -4]), [20, 30, -4]);
        assert_eq!(on_studs(&lawn, [14, -16, 7]), [14, -16, 7]);
        assert_eq!(on_studs(&Spec { form: Form::Sphere, ..plates.clone() }, [14, -16, 7]), [14, -16, 7]);
        // and moved, it goes a stud at a time and stays on them
        let mut state = State::new();
        state.form = Menu::Landscape;
        state.preset();
        state.spec.grass.style = Style::Plates;
        state.place = state.on_studs(state.place);
        state.grab = Some(DVec3::ZERO);
        for by in [[3, 0, 0], [4, 0, 0], [3, 7, 1], [0, 0, 2]] {
            state.move_by(by, DVec3::ZERO);
            assert!(state.place[0] % 10 == 0 && state.place[1] % 10 == 0 && state.place[2] % 4 == 0, "{:?}", state.place);
        }
        assert!(state.studs_note().is_none());
        state.place = [3, 0, 0];
        assert!(state.studs_note().is_some_and(|note| note.contains("3 units along x")));
    }
}
