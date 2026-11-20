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

/// A best-fit search under way (see [`State::snap_best`]).
struct Search {
    /// the numbers it may change, and how many times over it goes through them
    tunables: Vec<Tune>,
    rounds: usize,
    /// where it has got to: the round, the number, and the value of it to try next
    round: usize,
    which: usize,
    step: usize,
    /// the misfit it began with, once measured, and the least found so far
    start: Option<f64>,
    best: f64,
    /// the settings each value is tried from, and the whole spec they make
    at: Spec,
    full: Spec,
    /// the best settings found for the number being tried, if any beat `best`
    choice: Option<Spec>,
    /// whether this round has changed anything
    improved: bool,
    /// builds done, and the most there can be: it may well end sooner, when
    /// a round changes nothing
    done: usize,
    total: usize,
    /// whether a frame has been drawn since it was begun
    waited: bool,
    /// its progress bar (see [`State::jobs`]), and when it began by the editor's clock
    progress: Arc<Progress>,
    began_ms: f64,
}

/// One number the best-fit search may change.
#[derive(Clone, Copy)]
enum Tune {
    /// a point (by index) along an axis
    Point(usize, usize),
    Radius,
    Rise,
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

/// Where a form standing at `place` (in units) stands once a landscape of
/// studded plates is on the world's stud grid: its own cells' stud grid
/// (cell multiples of 5, see `brickloft_core::grass::style`) at whole
/// studs from the world's origin, 10 units, and its plates at whole plates
/// up, 4, each to the nearest. Any other form where it was.
///
/// The form's place and not its plates is what moves: the plates are laid
/// on the form's own grid, so that moving a landscape is the same bricks
/// wherever it stands, as moving any form is; a grid taken from where it
/// stands would lay other blocks, and so other ramps, each time it moved.
/// A River width under what a plated style builds set to that, and what
/// was asked and why, said (the user's rule: a setting that falls back
/// says what was built and why, and its control is set to it); `None` if
/// it was not under it. The user, 2026-11-20: "To make shores and beds
/// have plates, the minimum river width may be increased."
pub fn plates_river(grass: &mut brickloft_core::grass::Grass) -> Option<String> {
    let asked = grass.river;
    grass.river = grass.river.max(grass.clamped().river);
    river_asked(asked, grass)
}

/// Why a landscape's River width is not `asked`, if `asked` is under the
/// narrowest its style builds: a lawn's settings read from a line are
/// clamped already (`Grass::clamped`), so the MCP says what it was asked
/// from the line it was given.
pub fn river_asked(asked: i32, grass: &brickloft_core::grass::Grass) -> Option<String> {
    let least = brickloft_core::grass::PLATE_RIVER;
    (grass.style.plated() && asked < least).then(|| format!("{asked}% was asked; {least}% is built, the narrowest river of {}: a stream's water is then a stud (five cells) across, so that its bed is whole plates.", grass.style.title()))
}

pub fn on_studs(spec: &Spec, place: [i32; 3]) -> [i32; 3] {
    if spec.form != Form::Landscape || !spec.grass.style.plated() {
        return place;
    }
    let step = [2 * brickloft_core::studded::STUD, 2 * brickloft_core::studded::STUD, 2 * brickloft_core::studded::PLATE];
    [0, 1, 2].map(|k| (place[k] as f64 / step[k] as f64).round() as i32 * step[k])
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

/// Give a lawn the line it starts on if it has none: three points in a row
/// along x, a patch half as long again as it is wide (144 by 96, wide
/// enough for a usual hill in its middle under the slope at its edge: see
/// `brickloft_core::grass::USUAL_SIZE`), or as long as its stretch says,
/// as MCP gives it.
///
/// Where a landscape's edge is from its point `i`, of `points`, on its
/// ground `g`: along the way out of its outline at that point (between
/// the two sides that meet there), at the last covered cell, from outside
/// all it can reach inwards to its middle, and at the ground's height
/// there. Nothing for an outline of
/// fewer than three points, or where no cell along the way is covered.
///
/// Found by stepping along the way a half cell at a time, from the grown
/// slope's foot and the most the edge wobbles past it, which is a few
/// hundred cells asked of a table at most, once a build. (Worked out from
/// the outline, the edge would be the rounding, the wobble and the slope
/// done again here, and a second rule for one edge to keep the same as
/// the first.)
fn edge_from(points: &[DVec3], i: usize, g: &brickloft_core::grass::Ground) -> DVec3 {
    let p = points;
    if p.len() < 3 || i >= p.len() {
        return DVec3::ZERO;
    }
    // (the outline's turn: anticlockwise has its outside on the right of each side)
    let area: f64 = (0..p.len()).map(|k| { let (a, b) = (p[k], p[(k + 1) % p.len()]); a.x * b.y - b.x * a.y }).sum();
    let out = |a: DVec3, b: DVec3| { let d = (b - a).truncate().normalize_or_zero(); let n = brickloft_core::DVec2::new(d.y, -d.x); if area >= 0.0 { n } else { -n } };
    let (before, after) = (p[(i + p.len() - 1) % p.len()], p[(i + 1) % p.len()]);
    let way = (out(before, p[i]) + out(p[i], after)).normalize_or_zero().extend(0.0);
    let middle = p.iter().fold(DVec3::ZERO, |a, q| a + *q) / p.len() as f64;
    let (outmost, inmost) = (g.grown() + brickloft_core::grass::WOBBLE + 2.0, (p[i] - middle).truncate().length());
    let covered = |t: f64| { let at = p[i] + way * t; g.at(at.x.floor() as i32, at.y.floor() as i32).is_some_and(|place| place.covered) };
    // (in half cells, from outside in: the first covered is the edge)
    let steps = ((outmost + inmost) * 2.0).ceil() as i32;
    let Some(t) = (0..=steps).map(|k| outmost - k as f64 * 0.5).find(|t| covered(*t)) else { return DVec3::ZERO };
    // (On its point, or at the grown slope's foot, where the edge found is
    // within a cell of either: whether a cell is covered goes by its middle,
    // so the last covered step may be up to a cell off the line the edge
    // follows, and a dot a cell off its point on a landscape nobody changed
    // reads as moved.)
    let t = if covered(0.0) && t.abs() < 1.0 { 0.0 } else if (t - g.grown()).abs() < 1.0 { g.grown() } else { t };
    // (and as high as the ground is there: at the foot of the slope grown round a dug landscape, which is as deep as it was dug, drawn at the lawn's level it stood that far above its edge)
    let at = p[i] + way * t;
    let height = g.at(at.x.floor() as i32, at.y.floor() as i32).map_or(0.0, |place| place.height);
    way * t + DVec3::Z * height
}

/// How far past the size a new landscape is to be its starting dots are
/// spread, where its edge is rounded: see [`lay_lawn`].
const LAWN_SPREAD: f64 = 1.1;

/// The Curviness from which a landscape's corners are wholly rounded (see
/// `brickloft_core::grass::Grass::curvy`): below it they round off by
/// degrees, and the dots are spread by as much less.
const ROUNDED_FROM: f64 = 30.0;

/// A landscape is the area inside its dots (the user, 2026-11-19: never a
/// strip along a line): given one point, four dots round it, 158 by 106
/// apart where its edge is rounded, so that its edge, rounded inside them,
/// makes it 144 by 96, the size a new lawn is to be (see
/// `brickloft_core::grass::USUAL_SIZE`); 144 by 96 where it is square.
/// One given a reach, as MCP may give one, is the strip or the outline it
/// describes, made an area by its dots
/// (`brickloft_core::spec::landscape_area`).
pub(crate) fn lay_lawn(spec: &mut Spec) {
    if spec.points.len() < 2 {
        let at = spec.points.first().copied().unwrap_or(cell(0.0, 0.0, 0.0));
        if spec.radius > 0.0 {
            let long = if spec.stretch.x > 1.0 { spec.radius * spec.stretch.x } else { brickloft_core::grass::USUAL_LINE };
            spec.points = vec![at - DVec3::X * long.round(), at, at + DVec3::X * long.round()];
            spec.closed = false;
        } else {
            // (spread a tenth past the size it is to be, 144 by 96: the edge is rounded inside the four dots, and with them that far apart it was 131 by 87, a tenth short each way; the user asked for it "slightly wider", 2026-11-20. By less where the edge is less rounded, and not at all where it is square, as MCP's lawn starts: a square edge runs through the dots.)
            let spread = 1.0 + (LAWN_SPREAD - 1.0) * (spec.grass.curvy as f64 / ROUNDED_FROM).clamp(0.0, 1.0);
            let (wide, deep) = (((brickloft_core::grass::USUAL_LINE + brickloft_core::grass::USUAL_SIZE.1) * spread).round(), (brickloft_core::grass::USUAL_SIZE.1 * spread).round());
            spec.points = [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)].iter().map(|(x, y)| at + DVec3::new(x * wide, y * deep, 0.0)).collect();
            (spec.closed, spec.protrude) = (true, true);
        }
    }
    spec.stretch = DVec3::ONE;
    brickloft_core::spec::landscape_area(spec);
}

/// A plant of `kind` as the editor starts one: its settings and its usual
/// size, laid on its line if it lies along one. The seed is kept, so that
/// going from kind to kind and back finds the same plant.
fn usual_plant(spec: &mut Spec, kind: brickloft_core::tree::Kind) {
    use brickloft_core::tree::Tree;
    spec.tree = Tree { seed: spec.tree.seed, ..Tree::of(kind) };
    // (from one kind that lies along a line to another, the line is kept; and a plant in a pot is given its own width)
    spec.stretch = DVec3::ONE;
    usual_sizes(Menu::Plant, spec, |_| false);
    // (the range a lawn's touch saved without one is given: what every form starts with)
    spec.pull_reach = Spec::default().pull_reach;
    lay_line(spec);
}

/// A brick of the workspace: the brick, its colour (`None` for the player's
/// own in the game), and which form it belongs to (0 is the one being
/// edited, then the others in order).
pub type Painted = (CellBrick, Option<crate::paint::Rgba>, usize, [i32; 3]);

/// How the bricks of a form are coloured where it is drawn apart from the
/// others and is not a Bricks form: each brick by itself and its shade,
/// and by nothing else of the build. So a part of the form is coloured as
/// it would be with the whole, which is what lets the view colour only
/// the tiles a touch changed (see [`State::own_painter`] and
/// `tiles::Parts`). Two painters equal colour every brick alike.
#[derive(Clone, PartialEq, Debug)]
pub struct Painter {
    paint: Paint,
    /// whether each brick is its shade's colour of the pattern
    patterned: bool,
    /// the form's box, which a blend or stripes run across; `None` for a
    /// pattern, which has no use for it, so that a touch that grows a lawn
    /// is not taken for a change of every brick's colour
    bounds: Option<Bounds>,
    /// the axis colour runs along, and whether from its high end
    along: (usize, bool),
    /// where the form stands
    pub place: [i32; 3],
    /// its pond's water, as [`State::waters`] has it
    water: Option<(crate::paint::Rgba, u8)>,
}

impl Painter {
    fn of(built: &Built, paint: &Paint, bounds: Option<Bounds>, place: [i32; 3], spec: &Spec, water: Option<(crate::paint::Rgba, u8)>) -> Painter {
        let patterned = paint.mode == crate::paint::Mode::Pattern && built.shades.len() == built.bricks.len();
        // (a plant's blend or stripes run up it, from its foot, however it has been turned)
        let along = grows_along(spec).unwrap_or((paint.axis.min(2), false));
        Painter { paint: paint.clone(), patterned, bounds: (!patterned).then(|| bounds.unwrap_or(([0; 3], [1; 3]))), along, place, water }
    }

    /// Colour `brick`, of shade `shade` (any, where the form has no
    /// pattern), and `put` each piece: a brick of a blend or stripes is
    /// cut where the colour changes along it (see `Paint::cut_along`), and
    /// any other is put whole.
    pub fn paint(&self, brick: &CellBrick, shade: u8, mut put: impl FnMut(CellBrick, Option<crate::paint::Rgba>)) {
        if self.patterned {
            return put(*brick, self.paint.shade(shade));
        }
        let ((lo, hi), (axis, back)) = (self.bounds.unwrap_or(([0; 3], [1; 3])), self.along);
        if matches!(self.paint.mode, crate::paint::Mode::Blend | crate::paint::Mode::Stripes) {
            for (piece, colour) in self.paint.cut_along(brick, lo, hi, axis, back) {
                put(piece, colour);
            }
        } else {
            put(*brick, self.paint.colour_along(brick, lo, hi, axis, back));
        }
    }

    /// [`seen_through`] for a brick of this form in `colour`.
    pub fn through(&self, colour: Option<crate::paint::Rgba>) -> Option<crate::paint::Rgba> {
        seen_through(&[self.water], colour, 0)
    }
}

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

/// Read the mesh file at `path` and keep it in the imports folder.
fn read_mesh(path: &str) -> Result<OpenedMesh, brickloft_core::mesh::MeshError> {
    let (name, up, made) = crate::import::adopt(std::path::Path::new(path))?;
    let smooth = if made { brickloft_core::mesh::form::USUAL_SMOOTH } else { 0 };
    Ok((crate::import::open(&name, up, smooth)?, name, up, made))
}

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

/// A form as [`State::painted`] colours it: its build, its paint, its
/// box, where it stands and its spec.
type Shown<'a> = (&'a Built, &'a Paint, Option<Bounds>, [i32; 3], &'a Spec);

/// What is left of a form's bricks that a join cut, joined up again and
/// coloured (see [`loose_joined`]), with the paint and the box it was
/// coloured by.
type Loose = ((Paint, Option<Bounds>), Vec<(CellBrick, Option<crate::paint::Rgba>)>);

/// A join as its own thread sends it: the pieces, and for each form joined
/// (by its number among the forms joined) what is left of its cut bricks,
/// joined up and coloured there; none where it was put together here.
type Joined = (Vec<Piece>, Vec<Option<Loose>>);

/// The colour of a brick of `form`: of its build's brick `from`, or of
/// one the form had no brick for (a join's fillet), coloured as a brick
/// of the form standing there would be.
fn colour_of(form: Shown, from: Option<usize>, brick: &CellBrick) -> Option<crate::paint::Rgba> {
    let (built, paint, bounds, _, spec) = form;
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
}

/// The single cells left of `form`'s bricks that a join cut (its loose
/// `pieces`), coloured and joined into the largest blocks of one colour.
/// (Left as the rows they were found in, a cube moved into a cube was a
/// stack of single rows.)
///
/// It is most of the colouring of a large join: 2.1 million cells of a
/// sphere of radius 150 in an oak three times its size, 50 ms to colour
/// and 210 to join up, so it is done on the join's own thread (see
/// `State::union_elsewhere`), and here only when the form's paint has
/// changed since.
fn loose_joined<'p>(form: Shown, pieces: impl Iterator<Item = &'p Piece>) -> Vec<(CellBrick, Option<crate::paint::Rgba>)> {
    let cells: Vec<(CellBrick, Option<crate::paint::Rgba>)> = pieces.filter(|piece| piece.loose).map(|piece| (piece.brick, colour_of(form, piece.from, &piece.brick))).collect();
    // each with the number of its colour, which `joined` keeps blocks of one of
    let mut tones: Vec<Option<crate::paint::Rgba>> = Vec::new();
    let mut numbered = Vec::with_capacity(cells.len());
    for (cell, colour) in &cells {
        let tone = tones.iter().position(|known| known == colour).unwrap_or_else(|| {
            tones.push(*colour);
            tones.len() - 1
        });
        // (A form of more colours than a byte can number is not joined:
        // two colours would share a number. Numbered modulo 256 as they
        // were, a cell of the 257th colour was drawn in the first.)
        if tones.len() > 256 {
            return cells;
        }
        numbered.push((*cell, tone as u8));
    }
    brickloft_core::pattern::joined(numbered, form.4.max_ext.max(1)).into_iter().map(|(cell, tone)| (cell, tones[tone as usize])).collect()
}

/// A join being put together on another thread (see `State::pieces`):
/// what it is put together from, where its answer will come, the answer
/// once it has come, and its progress bar.
#[cfg(not(target_arch = "wasm32"))]
struct Joining {
    key: Vec<JoinKey>,
    answer: std::sync::mpsc::Receiver<Joined>,
    ready: Option<Joined>,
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
    joins: std::cell::RefCell<Option<(Vec<JoinKey>, std::rc::Rc<Vec<Piece>>, std::rc::Rc<Vec<Option<Loose>>>)>>,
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

    /// Where the form being edited ends up if moved by `by` units: there, if
    /// that is clear of the other forms, or else the nearest place straight
    /// up or straight out to one side that is. `None` if there is none.
    ///
    /// Two forms may not overlap: the game refuses a brick whose box
    /// overlaps another's, so forms pushed into each other would be sent
    /// with pieces missing. Clear is judged by each brick's box, as the game
    /// judges it. The way out is up or sideways and never down, so that a
    /// form dragged onto another comes to rest on top of it.
    fn clear_of_others(&self, by: [i32; 3]) -> Option<[i32; 3]> {
        self.clear_of(by, |_| true)
    }

    /// [`State::clear_of_others`], of the others `counts` says count.
    /// Without Ctrl a form moved into others is joined to them, but a
    /// Bricks form joins nothing (the user, 2026-11-18): a form moved into
    /// one stops on top of it or beside it as it would with Ctrl, and a
    /// Bricks form moved stops so against every form.
    fn clear_of(&self, by: [i32; 3], counts: impl Fn(&Item) -> bool) -> Option<[i32; 3]> {
        // only what shares its grid: grids pass through each other
        let taken: Vec<Standing> = self.others.iter().filter(|o| self.in_my_way(&o.spec) && counts(o)).flat_map(|o| lots(&o.built, &o.spec, o.place)).map(|(bricks, place)| Standing::new(&bricks, place)).collect();
        let mine: Vec<(Vec<[i32; 3]>, [i32; 3])> = lots(&self.built, &self.spec, self.place).into_iter().map(|(bricks, place)| (cells_of(&bricks).collect(), place)).collect();
        way_out(&mine, &taken, by)
    }

    /// Join the form being edited to the forms on its grid that it now
    /// overlaps, by a smooth union, or let it go of them if it overlaps
    /// none. Called after it is moved, or rebuilt after being reshaped.
    ///
    /// The other forms stay where they are. They were once pushed out of
    /// the way, up or to a side, and the user found a workspace that
    /// rearranged itself behind their back no help (2026-11-18). The game
    /// refuses a brick whose box overlaps another's, so two forms that
    /// overlap must be one build: joined. A join it already had keeps its
    /// blend; a new one starts at [`SMOOTH_BLEND`]. `lean` is the way the
    /// form was moving, for `settle_joins`; `moved` says whether it was
    /// moved, or only rebuilt.
    ///
    /// Rebuilt in place, it is joined only where it overlaps a form not
    /// joined already: one that is joined is part of a join with it
    /// already (as when a saved workspace is opened), and taking a new
    /// blend for that would move the forms of a join someone set up.
    fn join_where_touching(&mut self, lean: [i32; 3], moved: bool) {
        // (placed bricks join nothing, and nothing joins them)
        if self.others.is_empty() || self.is_bricks() {
            return;
        }
        let mine = Standing::new(&self.built.bricks, self.place);
        let met: Vec<bool> = self.others.iter().filter(|o| self.in_my_way(&o.spec) && !State::is_placed(o) && mine.meets(cells_of(&o.built.bricks), o.place)).map(|o| o.spec.blend.is_some()).collect();
        let was = self.spec.blend;
        if met.is_empty() {
            self.spec.blend = None;
        } else if moved || met.iter().any(|joined| !joined) {
            self.spec.blend = Some(was.unwrap_or(SMOOTH_BLEND));
            self.settle_joins(lean);
        }
        if self.spec.blend != was {
            self.scene += 1;
        }
    }

    /// The mark Randomize puts on a plant it sets down, in the plant's
    /// `weights`: [`MADE`], and two numbers worked out from everything
    /// about the plant as it was set down (its settings, its colours, and
    /// where it stands from the lawn's place).
    ///
    /// This is how the next Randomize knows which plants to take away:
    /// those whose mark still agrees with what they are. A plant the user
    /// has moved, resized, recoloured or changed in any way no longer
    /// agrees and is the user's, as one added by hand is, which has no
    /// mark at all. Moving the lawn and its plants together changes none
    /// of them. The other way was a list of the plants made, kept by the
    /// editor: a list is forgotten by a save, a copy and a paste, and has
    /// to be kept in step with every undo, where a mark is part of the
    /// form and goes wherever the form goes.
    fn mark_of(spec: &Spec, paint: &Paint, from_lawn: [i32; 3]) -> Vec<f64> {
        let plain = Spec { weights: Vec::new(), grid: LEVEL, grid_at: [0.0; 3], on_grid: 0, ..spec.clone() };
        let text = format!("{}|{:?}|{:?}|{:?}", brickloft_core::report::spec_text(&plain), paint.mode, paint.colours, from_lawn);
        // (FNV-1a, 64 bits: http://www.isthe.com/chongo/tech/comp/fnv/ ; in two halves, each a whole number a save writes exactly)
        let hash = text.bytes().fold(0xcbf29ce484222325u64, |hash, byte| (hash ^ byte as u64).wrapping_mul(0x100000001b3));
        vec![MADE, (hash >> 32) as f64, (hash & 0xffff_ffff) as f64]
    }

    /// Give every plant Randomize set on the lawn being edited, and that has
    /// not been changed since, leaves walked through or not as the lawn's
    /// **Leaves can be walked through in the game** says
    /// (`brickloft_core::grass::Grass::soft`), each still marked as made,
    /// so that the next Randomize still takes it away. A plant the user has
    /// changed is the user's, and keeps its own tick. Returns how many were
    /// changed. Nothing is built again: the tick changes what the game's
    /// file says of a brick, not where any is.
    pub fn soften_plants(&mut self) -> usize {
        let (lawn, soft) = (self.place, self.spec.grass.soft);
        let mut forms: Vec<(Spec, Paint, [i32; 3])> = self.others.iter().map(|other| (other.spec.clone(), other.paint.clone(), other.place)).collect();
        let changed = State::soften(&mut forms, lawn, soft);
        for (other, (spec, _, _)) in self.others.iter_mut().zip(forms) {
            other.spec = spec;
        }
        if changed > 0 {
            self.scene += 1;
        }
        changed
    }

    /// [`State::soften_plants`] over a list of forms as MCP has them: the
    /// plants made for the lawn standing at `lawn` are given leaves walked
    /// through if `soft`, and marked again.
    pub fn soften(forms: &mut [(Spec, Paint, [i32; 3])], lawn: [i32; 3], soft: bool) -> usize {
        let mut changed = 0;
        for (spec, paint, place) in forms.iter_mut().filter(|(spec, paint, place)| spec.tube != soft && State::is_made(spec, paint, *place, lawn)) {
            spec.tube = soft;
            spec.weights = State::mark_of(spec, paint, [0, 1, 2].map(|k| place[k] - lawn[k]));
            changed += 1;
        }
        changed
    }

    /// Whether a form is a plant Randomize set down that has not been changed since (see [`State::mark_of`]).
    fn is_made(spec: &Spec, paint: &Paint, place: [i32; 3], lawn: [i32; 3]) -> bool {
        spec.form == Form::Tree && spec.weights.first() == Some(&MADE) && spec.weights == State::mark_of(spec, paint, [0, 1, 2].map(|k| place[k] - lawn[k]))
    }

    /// A plant as the editor starts one of its kind, at a size and seed
    /// of its own, in the set of its kind's colours that goes with the
    /// lawn's `season` (the number of the lawn's own set: Lawn, Meadow,
    /// Dry, Autumn, Winter).
    ///
    /// (It made a whole `State` for each plant, to have its usual settings:
    /// a landscape of 48 plants made 48 editors. It is the same plant made
    /// from what `State::usual_tree` is made of: see the test
    /// `a_plant_randomize_sets_down_is_the_plant_a_whole_editor_made`.)
    fn plant_form(kind: brickloft_core::tree::Kind, height: f64, spread: f64, seed: u64, season: usize) -> (Spec, Paint) {
        use brickloft_core::tree::{Kind, KINDS};
        let mut spec = Spec { form: Form::Tree, points: usual_points(Menu::Plant, 0.0).0, ..editor_spec() };
        usual_plant(&mut spec, kind);
        (spec.tree.seed, spec.rise, spec.radius) = (seed, Some(height), spread);
        let sets = crate::paint::palettes(KINDS[kind as usize].1);
        // which of the kind's sets: by the season where it has one for it, and any of them (by its seed) where its sets are colours of flower
        let any = seed as usize % sets.len();
        let set = match (kind, season) {
            (Kind::Pine | Kind::ScotsPine, 4) => 1,
            (Kind::Pine | Kind::ScotsPine, _) => 0,
            (Kind::Oak, 3) => 1 + seed as usize % 2,
            (Kind::Beech | Kind::Birch, 3) => 1,
            (Kind::Willow, 3) => 2,
            (Kind::Oak | Kind::Beech | Kind::Birch | Kind::Willow, _) => 0,
            // (A cherry in blossom, of any of its four, but in autumn; white under snow. In its summer leaf a cherry 45 tall is dark branches with a few leaves on them, which among birches read as a dead tree.)
            (Kind::Cherry, 3) => 5,
            (Kind::Cherry, 4) => 2,
            (Kind::Cherry, _) => seed as usize % 4,
            (Kind::Hydrangea, 4) => 2,
            _ => any,
        };
        // (as full of leaf as they come: in scale with a lawn a tree is half its usual size or less, and its leaves are fewer for it)
        // (and a kapok, the jungle's canopy, whose crown closes over it)
        if matches!(kind, Kind::Oak | Kind::Beech | Kind::Willow | Kind::Kapok) {
            spec.tree.fullness = 100;
        }
        // (in winter the broadleaf trees are bare)
        if season == 4 && matches!(kind, Kind::Oak | Kind::Beech | Kind::Birch | Kind::Willow) {
            spec.tree.extras = true;
        }
        (spec, Paint { mode: crate::paint::Mode::Pattern, colours: sets[set.min(sets.len() - 1)].to_vec(), ..Paint::default() })
    }

    /// Make the lawn being edited a landscape, from `seed`: its ground
    /// sculpted into hills, ponds, a river and a waterfall
    /// (`brickloft_core::grass::land::compose`), and trees, bushes and
    /// flowers set where each belongs on it (`land::planting`), `density`
    /// of them from 0 to 100. Says what was made, or why nothing was.
    ///
    /// The touches replace the lawn's own. The plants are forms of their
    /// own on the lawn's grid, joined into it so that the grass gives way
    /// to them, each to be picked, moved, changed or taken away like any
    /// form. The plants the last Randomize set down are taken away first,
    /// unless they have been changed since ([`State::mark_of`]).
    ///
    /// All of it is one change, made between two notes of the workspace,
    /// so one Ctrl + Z takes it back. The plants are set down without
    /// bricks and built behind the window one at a time
    /// ([`State::build_owed`]): built here, twenty trees stopped the
    /// window for a second or two.
    pub fn randomize_lawn(&mut self, seed: u64, density: i32) -> Result<Made, String> {
        use brickloft_core::grass::land;
        if !self.is_grass() {
            return Err("Randomize makes a landscape of a patch of grass: choose one first".into());
        }
        if self.spec.turned != brickloft_core::shapes::UPRIGHT || self.spec.flip.contains(&true) {
            return Err("A lawn that has been turned or flipped cannot be made a landscape: its ground is no longer under it".into());
        }
        self.catch_up();
        self.record();
        // Its fall faces the view the first press was made in, and every
        // later press keeps that facing (the user, 2026-11-18): another
        // landscape is another for the same view, not for wherever the
        // camera has since been turned. Rounded to 5 degrees, so that a
        // view a little turned is the same landscape.
        if self.spec.grass.facing < 0 {
            let looking = self.camera_at.1;
            let heading = looking[1].atan2(looking[0]).to_degrees();
            self.spec.grass.facing = ((heading / 5.0).round() * 5.0).rem_euclid(360.0) as i32;
        }
        let composed = land::compose(&fitted(self.most_cells, &self.full_spec()), seed, Some(self.spec.grass.facing));
        if composed.pulls.is_empty() {
            return Err("The lawn is too small to make a landscape of".into());
        }
        let set = land::settings(&self.spec);
        (self.spec.grass.raised, self.spec.grass.cliffs, self.spec.grass.water) = (set.grass.raised, set.grass.cliffs, set.grass.water);
        self.spec.pulls = composed.pulls.clone();
        self.touched = None;
        self.rebuild(|| 0.0);
        if let Some(problem) = &self.problem {
            return Err(problem.clone());
        }
        // the plants the last Randomize made, and has not seen changed, go
        let lawn = self.place;
        let before = self.others.len();
        self.others.retain(|other| !State::is_made(&other.spec, &other.paint, other.place, lawn));
        let replaced = before - self.others.len();
        // and those that belong on this ground are set down
        let ground = brickloft_core::spec::lawn_ground(&fitted(self.most_cells, &self.full_spec())).ok_or("the lawn has no ground")?;
        // (the season its plants are in: its climate's, an autumn's trees in their autumn colours where a kind has them, a winter's pines under snow; it was the ground's colours' set, which was chosen apart from the climate)
        let season = crate::paint::grass_set_of(self.spec.grass.climate);
        let mut plants = Vec::new();
        self.spec.grass.foliage = density.clamp(0, 100);
        let climate = self.spec.grass.climate;
        for planted in land::planting(&ground, seed, land::Density::of(&self.spec.grass), climate) {
            // (no flowers or fungi under snow)
            use brickloft_core::tree::Category;
            if season == 4 && matches!(planted.kind.plant().category, Category::Flower | Category::Fungi) {
                continue;
            }
            let (mut spec, paint) = State::plant_form(planted.kind, planted.height, planted.spread, planted.seed, season);
            // (its own fullness, count and bend, drawn within its kind's by `land::planting`, and a Joshua tree's trunk; but an oak, a beech, a willow and a kapok as full of leaf as they come, see `plant_form`)
            if !matches!(planted.kind, brickloft_core::tree::Kind::Oak | brickloft_core::tree::Kind::Beech | brickloft_core::tree::Kind::Willow | brickloft_core::tree::Kind::Kapok) {
                spec.tree.fullness = planted.fullness;
            }
            (spec.tree.count, spec.tree.bend, spec.tree.trunk) = (planted.count, planted.bend, planted.trunk);
            // on the lawn's grid, joined into the lawn with a sharp crease, its foot a cell into the soil where it stands
            (spec.grid, spec.grid_at, spec.on_grid, spec.blend) = (self.spec.grid, self.spec.grid_at, self.spec.on_grid, Some(0.0));
            // (its leaves walked through or not as the landscape says, see `Grass::soft`)
            spec.tube = self.spec.grass.soft;
            let from_lawn = [2 * planted.cell[0], 2 * planted.cell[1], 2 * (planted.top - 1 + planted.lift)];
            let place = [0, 1, 2].map(|k| lawn[k] + from_lawn[k]);
            spec.weights = State::mark_of(&spec, &paint, from_lawn);
            plants.push((planted.kind, place, planted.height, planted.spread));
            self.others.push(Item { spec, paint, place, built: Built::default(), bounds: None, picked: false, owed: true });
        }
        self.spec.grass.landscape = seed;
        self.scene += 1;
        // (for Cancel while its plants are built: see `cancel`)
        self.randomized = Some(self.snapshot());
        Ok(Made { seed, touches: composed.pulls.len(), ponds: composed.ponds, fall: composed.fall, tries: composed.tries, plants, replaced })
    }

    /// Build the forms that were set down without bricks, one at a time on
    /// another thread, and put each one's bricks in place when they are
    /// ready. Returns whether any were this time. Called once a frame.
    ///
    /// One at a time, because a plant's build already uses every core
    /// (`brickloft_core::par`): two at once would each take twice as
    /// long and the first would be seen no sooner.
    ///
    /// The builds are one job with one progress bar ([`State::jobs`]):
    /// how many of the forms are built, and how far the one under way has
    /// got, out of how many there were when the first was begun.
    #[cfg(not(target_arch = "wasm32"))]
    pub fn build_owed(&mut self) -> bool {
        let (mut arrived, most) = (false, self.most_cells);
        if let Some(owed) = self.owed.take() {
            match owed.answer.try_recv() {
                Ok(result) => {
                    // (a plant that could not be built has no bricks, and says why when it is chosen and built as the form being edited)
                    let built = result.unwrap_or_default();
                    for item in self.others.iter_mut().filter(|item| item.owed && fitted(most, &item.spec) == owed.of) {
                        (item.bounds, item.built, item.owed) = (bounds_of(&built), built.clone(), false);
                    }
                    self.scene += 1;
                    arrived = true;
                }
                Err(std::sync::mpsc::TryRecvError::Empty) => {
                    if let Some(planting) = &self.planting {
                        let left = self.others.iter().filter(|item| item.owed).count();
                        let done = planting.total.saturating_sub(left) as f64 + owed.progress.fraction().unwrap_or(0.0) as f64;
                        planting.progress.reach(done / planting.total.max(1) as f64);
                    }
                    self.owed = Some(owed);
                    return false;
                }
                // (cancelled, or came to grief: built again below if it is still owed)
                Err(std::sync::mpsc::TryRecvError::Disconnected) => {}
            }
        }
        if let Some(next) = self.others.iter().find(|item| item.owed) {
            let of = fitted(self.most_cells, &next.spec);
            let (answer, progress) = build_elsewhere(of.clone(), true);
            self.owed = Some(Owed { of, answer, progress });
            if self.planting.is_none() {
                self.planting = Some(Planting { progress: Progress::new(), began_ms: crate::now_ms(), total: self.owed() });
            }
        } else {
            (self.planting, self.randomized) = (None, None);
        }
        arrived
    }

    /// [`State::build_owed`] where there are no threads: one form a frame, here.
    #[cfg(target_arch = "wasm32")]
    pub fn build_owed(&mut self) -> bool {
        let most = self.most_cells;
        let Some(item) = self.others.iter_mut().find(|item| item.owed) else { return false };
        let built = build(&fitted(most, &item.spec)).unwrap_or_default();
        (item.bounds, item.built, item.owed) = (bounds_of(&built), built, false);
        self.scene += 1;
        true
    }

    /// Build every form that was set down without bricks, here and now:
    /// before the workspace is saved, copied or told to Claude, which
    /// need every brick. Returns whether any were built.
    pub fn build_owed_now(&mut self) -> bool {
        if let Some(owed) = self.owed.take() {
            owed.progress.cancel();
        }
        (self.planting, self.randomized) = (None, None);
        let (mut any, most) = (false, self.most_cells);
        for item in self.others.iter_mut().filter(|item| item.owed) {
            let built = build(&fitted(most, &item.spec)).unwrap_or_default();
            (item.bounds, item.built, item.owed) = (bounds_of(&built), built, false);
            any = true;
        }
        if any {
            self.scene += 1;
        }
        any
    }

    /// How many forms are still waiting for their bricks.
    pub fn owed(&self) -> usize {
        self.others.iter().filter(|item| item.owed).count()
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

    /// Add copies of forms to the workspace, standing as they stood with
    /// each other when they were copied, and as a group clear of what is
    /// already there.
    pub fn paste(&mut self, forms: Vec<Placed>) {
        let Some(first) = forms.first().map(|f| f.2) else { return };
        let mut origin = None;
        // The grid of the first form pasted becomes the grid being worked
        // on, so that a pasted form joins the forms beside it. (Pasting
        // onto a grid of its own made every paste a separate grid, to be
        // moved and turned apart from what it was pasted next to.) Any
        // further grids in what is pasted stay grids of their own, numbered
        // after the ones already here.
        let (joined, here) = (forms[0].0.on_grid, (self.spec.on_grid, self.spec.grid, self.spec.grid_at));
        let after = self.next_grid();
        for (mut spec, paint, place) in forms {
            if spec.on_grid == joined {
                (spec.on_grid, spec.grid, spec.grid_at) = here;
            } else {
                spec.on_grid += after;
            }
            // the first is set down beside what is there; the rest keep
            // their distance from it
            let at = origin.map(|o: [i32; 3]| [0, 1, 2].map(|k| o[k] + place[k] - first[k]));
            self.add_form_at(spec, at);
            self.paint = paint;
            origin.get_or_insert(self.place);
            self.refresh(|| 0.0);
        }
    }

    /// Put `forms` in place of the whole workspace, as opening a save does:
    /// each with its own colours, place and grid, the first the one being
    /// edited. One step to undo.
    pub fn open(&mut self, forms: Vec<Placed>) {
        if forms.is_empty() {
            return;
        }
        self.record();
        self.undone.push(self.snapshot());
        self.redone.clear();
        self.restore(forms);
    }

    fn snapshot(&self) -> Snapshot {
        std::iter::once((self.full_spec(), self.paint.clone(), self.place)).chain(self.others.iter().map(|i| (i.spec.clone(), i.paint.clone(), i.place))).collect()
    }

    /// Note the workspace if it has changed since it was last noted, as a
    /// step that can be undone. Called once a frame while nothing is being
    /// dragged, so that a whole drag is one step and not one per pixel.
    pub fn record(&mut self) {
        let now = self.snapshot();
        if now == self.noted {
            return;
        }
        // Choosing another form to edit only reorders the workspace: that is
        // not a change to undo.
        let same_forms = now.len() == self.noted.len() && now.iter().all(|f| self.noted.contains(f)) && self.noted.iter().all(|f| now.contains(f));
        if !same_forms && !self.noted.is_empty() {
            self.undone.push(std::mem::take(&mut self.noted));
            if self.undone.len() > HISTORY {
                self.undone.remove(0);
            }
            self.redone.clear();
        }
        self.noted = now;
    }

    /// Put the workspace back as a snapshot has it.
    fn restore(&mut self, snapshot: Snapshot) {
        // The bricks the workspace has now are kept for whichever of the
        // snapshot's forms are the same forms: a form's bricks follow from
        // how it is described, wherever it stands and whatever its grid.
        // Every form was built again, always. Taking back the move of a
        // cube then built the lawn beside it afresh, a second or more for
        // a large one, and so did every change Claude made through MCP,
        // which puts the workspace back whole each time.
        // (but for a form still waiting for its bricks, which has none to keep)
        let most = self.most_cells;
        let mut kept: Vec<(Spec, Built, Option<Bounds>)> = std::mem::take(&mut self.others).into_iter().filter(|o| !o.owed).map(|o| (fitted(most, &o.spec), o.built, o.bounds)).collect();
        let mine = fitted(most, &self.full_spec());
        if self.built_from.as_ref() == Some(&mine) && self.problem.is_none() && !self.built.unmeasured {
            kept.push((mine, std::mem::take(&mut self.built), self.bounds));
        }
        // (and the bricks set aside the last time, for a form that comes back: see below)
        kept.append(&mut self.spare);
        let mut again = |spec: &Spec| -> Option<(Built, Option<Bounds>)> {
            let wanted = fitted(most, spec);
            let at = kept.iter().position(|(from, ..)| *from == wanted)?;
            // (taken, not copied, unless another of the snapshot's forms is the same again)
            Some(kept.iter().skip(at + 1).any(|(from, ..)| *from == wanted).then(|| (kept[at].1.clone(), kept[at].2)).unwrap_or_else(|| { let (_, built, bounds) = kept.swap_remove(at); (built, bounds) }))
        };
        let mut forms = snapshot.clone().into_iter();
        let Some((spec, paint, place)) = forms.next() else { return };
        let own = again(&spec);
        let wanted = fitted(most, &spec);
        self.others = forms
            .map(|(spec, paint, place)| {
                let found = again(&spec);
                // (a plant of a landscape that has no bricks to hand is set down without, and built behind the window with the rest: a landscape opened from a save, or made again after being taken back before its trees were built, is twenty of them)
                if found.is_none() && spec.form == Form::Tree && spec.weights.first() == Some(&MADE) {
                    return Item { bounds: None, spec, paint, place, built: Built::default(), picked: false, owed: true };
                }
                let (built, bounds) = found.unwrap_or_else(|| {
                    let built = crate::import::built(&fitted(most, &spec)).unwrap_or_default();
                    let bounds = bounds_of(&built);
                    (built, bounds)
                });
                Item { bounds, spec, paint, place, built, picked: false, owed: false }
            })
            .collect();
        self.load_spec(spec);
        self.paint = paint;
        self.place = place;
        self.built_from = None;
        if let Some((built, bounds)) = own {
            (self.built, self.bounds, self.problem) = (built, bounds, None);
            // (the form its kept bricks were built from, which the form as edited may not be: see `take_item`)
            self.built_from = Some(wanted);
        } else if self.form == Menu::Imported {
            // (a mesh is built behind the window, and until it is, it is not drawn as the bricks of whatever was here before)
            (self.built, self.bounds) = (Built::default(), None);
        }
        // The bricks of the forms this took away are set aside, and are
        // theirs again if they come back: a change taken back and then
        // made again builds nothing. Without it, making again a landscape
        // that had been taken back built its twenty trees over. As many
        // forms as a large landscape has, and no more.
        kept.truncate(SPARE_FORMS);
        let mut bricks = 0;
        kept.retain(|(_, built, _)| {
            bricks += built.bricks.len();
            bricks <= SPARE_BRICKS
        });
        self.spare = kept;
        self.owed = None;
        self.scene += 1;
        self.noted = snapshot;
    }

    /// Take back the last change. Returns whether there was one.
    pub fn undo(&mut self) -> bool {
        self.record();
        let Some(before) = self.undone.pop() else { return false };
        self.redone.push(self.snapshot());
        self.restore(before);
        true
    }

    /// Make again the change last taken back.
    pub fn redo(&mut self) -> bool {
        let Some(after) = self.redone.pop() else { return false };
        self.undone.push(self.snapshot());
        self.restore(after);
        true
    }

    /// Take the form being edited out of the workspace. The last one stays.
    pub fn remove_active(&mut self) {
        if let Some(item) = self.others.pop() {
            self.take_item(item);
        }
    }

    /// Whether the form being edited was moved into other forms on
    /// purpose (`Spec::blend`). A joined form is not pushed clear of the
    /// others when one of them is reshaped, and is made one build with
    /// them (see `painted`). Moving it without Ctrl sets it clear again.
    pub fn joined(&self) -> bool {
        self.spec.blend.is_some()
    }

    /// Move every joined form that stands half a microbrick off the form it
    /// is joined to onto that form's cells, by half a microbrick along each
    /// axis it is off on (`brickloft_core::blend::settled`, which says why).
    /// `lean` is the way the form being edited should move, for a drag.
    /// Returns whether any form moved.
    ///
    /// Called when a drag joins a form and again on every `refresh`, so that
    /// a join made any other way (by Claude, from a save made before forms
    /// were settled, by pasting) is settled too, and there is one rule and
    /// not one for each way in.
    fn settle_joins(&mut self, lean: [i32; 3]) -> bool {
        let count = 1 + self.others.len();
        if (0..count).all(|n| if n == 0 { self.spec.blend.is_none() } else { self.others[n - 1].spec.blend.is_none() }) {
            return false;
        }
        let mut moved = false;
        // (one at a time, each from where the ones before it now stand)
        for n in 0..count {
            let to = {
                let members: Vec<Member> = std::iter::once((&self.spec, &self.built, self.place)).chain(self.others.iter().map(|o| (&o.spec, &o.built, o.place))).map(|(spec, built, place)| Member { spec, built, place, grid: join_grid(spec) }).collect();
                brickloft_core::blend::settled(&members, n, if n == 0 { lean } else { [0; 3] })
            };
            let place = if n == 0 { &mut self.place } else { &mut self.others[n - 1].place };
            moved |= *place != to;
            *place = to;
        }
        if moved {
            self.scene += 1;
        }
        moved
    }

    /// Why the form being edited, if it is joined, is cut where it meets
    /// another form and not fitted afresh with it: said in the panel under
    /// the blend, which would otherwise seem to do nothing. `None` if it is
    /// not joined, or blends with every form on its grid.
    ///
    /// The reasons are `brickloft_core::blend`'s: a join is fitted on the
    /// cells the two forms share, and a pattern's bricks are not its form.
    pub fn unblended(&self) -> Option<&'static str> {
        if !self.joined() {
            return None;
        }
        if !self.built.shades.is_empty() {
            return Some("A form laid as a pattern is joined by cutting alone: the blend does nothing to it.");
        }
        let half_off = |place: [i32; 3]| (0..3).any(|k| (place[k] - self.place[k]).rem_euclid(2) == 1);
        let mut others = self.others.iter().filter(|o| self.in_my_way(&o.spec));
        if others.clone().any(|o| half_off(o.place)) {
            // (a joined form is settled onto the cells of the form it stands deepest in: this is one it could not also be lined up with)
            return Some("Two of the forms this one meets stand half a microbrick off one another, so it lines up with one of them only and is joined to the other by cutting alone. Move either of those by half a microbrick to blend all three.");
        }
        others.any(|o| !o.built.shades.is_empty()).then_some("A form laid as a pattern is joined by cutting alone: the blend does nothing where this form meets one.")
    }

    /// `brickloft_core::blend::union` of `members`, put together on
    /// another thread with a progress bar; `None` while it is still being
    /// put together. `key` is what it is put together from.
    ///
    /// A join was put together here, as the view was drawn: a few
    /// milliseconds for most, but a large tree joined to a sphere in its
    /// crown took four seconds, all of them with the window held and no
    /// bar to say why. It is waited for as long as [`State::patience_ms`]
    /// says, so a quick join is put together in the frame that asked for
    /// it; a slow one is drawn apart until it comes, which is how joined
    /// forms are drawn while one is dragged ([`State::poll_join`] tells the
    /// view when it has come). The forms' bricks are copied for the other
    /// thread, which a join of the largest forms takes a few milliseconds
    /// for, and only where forms are joined at all.
    #[cfg(not(target_arch = "wasm32"))]
    fn union_elsewhere(&self, key: &[JoinKey], members: &[Member], paints: Vec<(Paint, Option<Bounds>)>, patience_ms: f64) -> Option<Joined> {
        let wait = std::time::Duration::from_secs_f64(patience_ms.max(0.0) / 1000.0);
        let mut joining = self.joining.borrow_mut();
        if let Some(under_way) = joining.as_mut().filter(|j| j.key == key) {
            if let Some(ready) = under_way.ready.take() {
                *joining = None;
                return Some(ready);
            }
            return match under_way.answer.recv_timeout(wait) {
                Ok(ready) => {
                    *joining = None;
                    Some(ready)
                }
                Err(std::sync::mpsc::RecvTimeoutError::Timeout) => None,
                // (its thread came to grief: put together here, as it always was)
                Err(std::sync::mpsc::RecvTimeoutError::Disconnected) => {
                    *joining = None;
                    Some((brickloft_core::blend::union(members), Vec::new()))
                }
            };
        }
        // a join of other forms, or none: this one begun in its place
        if let Some(old) = joining.take() {
            old.progress.cancel();
        }
        let owned: Vec<(Spec, Built, [i32; 3], u32)> = members.iter().map(|m| (m.spec.clone(), m.built.clone(), m.place, m.grid)).collect();
        let (answer_to, answer) = std::sync::mpsc::channel();
        let progress = Progress::new();
        let theirs = progress.clone();
        std::thread::spawn(move || {
            let members: Vec<Member> = owned.iter().map(|(spec, built, place, grid)| Member { spec, built, place: *place, grid: *grid }).collect();
            let start = crate::now_ms();
            if let Ok(pieces) = brickloft_core::progress::run(&theirs, || brickloft_core::blend::union(&members)) {
                // (and what is left of the cut bricks coloured and joined up, here and not in the frame the join comes in: see `loose_joined`)
                let loose = members.iter().zip(&paints).enumerate().map(|(n, (m, (paint, bounds)))| Some(((paint.clone(), *bounds), loose_joined((m.built, paint, *bounds, m.place, m.spec), pieces.iter().filter(|p| p.member == n))))).collect();
                crate::timing::note("join", crate::now_ms() - start);
                let _ = answer_to.send((pieces, loose));
            }
        });
        match answer.recv_timeout(wait) {
            Ok(ready) => Some(ready),
            Err(_) => {
                *joining = Some(Joining { key: key.to_vec(), answer, ready: None, progress, began_ms: crate::now_ms() });
                None
            }
        }
    }

    /// Whether a join put together behind the window has come since the
    /// last frame: the view is then drawn again, with it. Called once a
    /// frame.
    #[cfg(not(target_arch = "wasm32"))]
    pub fn poll_join(&mut self) -> bool {
        let came = {
            let mut joining = self.joining.borrow_mut();
            match joining.as_mut().filter(|j| j.ready.is_none()).map(|j| j.answer.try_recv()) {
                Some(Ok(ready)) => {
                    if let Some(under_way) = joining.as_mut() {
                        under_way.ready = Some(ready);
                    }
                    true
                }
                // (its thread came to grief: the join is put together here when next it is asked for)
                Some(Err(std::sync::mpsc::TryRecvError::Disconnected)) => true,
                _ => false,
            }
        };
        if came {
            self.scene += 1;
        }
        came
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
    fn pieces(&self, forms: &[Shown], patience_ms: f64) -> (std::rc::Rc<Vec<Piece>>, std::rc::Rc<Vec<Option<Loose>>>) {
        // (less than `as_fitted` strips: the blend and the cut change the join, and so does which grid)
        let key: Vec<JoinKey> = forms.iter().map(|(built, _, _, place, spec)| (Spec { grid: LEVEL, grid_at: [0.0; 3], on_grid: join_grid(spec), ..(*spec).clone() }, *place, built.bricks.len(), built.unmeasured)).collect();
        if let Some((from, pieces, loose)) = &*self.joins.borrow() {
            if *from == key {
                return (pieces.clone(), loose.clone());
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
        let joined = if members.iter().any(|m| m.spec.blend.is_some()) { self.union_elsewhere(&key, &members, fitted.iter().map(|&n| (forms[n].1.clone(), forms[n].2)).collect(), patience_ms) } else { Some((brickloft_core::blend::union(&members), Vec::new())) };
        #[cfg(target_arch = "wasm32")]
        let joined = Some((brickloft_core::blend::union(&members), Vec::new()));
        let Some(joined) = joined else {
            // Each form's own bricks, uncut, as a form being dragged is
            // drawn, but for one taken away from others, which is drawn as
            // glass (`ghosts`). Not kept: asked again once the join comes.
            let apart = forms.iter().enumerate().filter(|(_, form)| !brickloft_core::blend::carves(form.4)).flat_map(|(member, form)| form.0.bricks.iter().enumerate().map(move |(n, brick)| Piece { brick: *brick, member, from: Some(n), loose: false }));
            return (std::rc::Rc::new(apart.collect()), std::rc::Rc::new(Vec::new()));
        };
        let (joined, loose_of_member) = joined;
        let mut loose = vec![None; forms.len()];
        for (member, done) in loose_of_member.into_iter().enumerate() {
            loose[fitted[member]] = done;
        }
        let mut all: Vec<Piece> = joined.into_iter().map(|p| Piece { member: fitted[p.member], ..p }).collect();
        for (member, form) in forms.iter().enumerate().filter(|(_, form)| form.4.form == Form::Bricks) {
            all.extend(form.0.bricks.iter().enumerate().map(|(n, brick)| Piece { brick: *brick, member, from: Some(n), loose: false }));
        }
        let (pieces, loose) = (std::rc::Rc::new(all), std::rc::Rc::new(loose));
        *self.joins.borrow_mut() = Some((key, pieces.clone(), loose.clone()));
        (pieces, loose)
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
        self.painted_waiting(self.patience_ms, &|_| true)
    }

    /// [`State::painted`] for the forms `want` says yes to (0 is the one
    /// being edited, then the others in order), and none of the others'
    /// bricks. The view makes its two sets again apart (see `lib.rs`): a
    /// touch of the brush on the form being edited coloured every brick of
    /// the others as well, to be thrown away.
    pub fn painted_of(&self, want: &dyn Fn(usize) -> bool) -> Vec<Painted> {
        self.painted_waiting(self.patience_ms, want)
    }

    /// [`State::painted`] with every join put together, however long that
    /// takes: for bricks that are copied or saved, which must be the
    /// joined ones and not the forms drawn apart while a join is put
    /// together behind the window (see `union_elsewhere`).
    pub fn painted_whole(&self) -> Vec<Painted> {
        // (an hour: `Duration` holds no endless wait)
        self.painted_waiting(3_600_000.0, &|_| true)
    }

    /// Whether the forms are drawn joined (see [`State::painted`]): some
    /// form has a blend, and no form is being dragged, unless one is cut
    /// out of another, which is nothing without its cut.
    fn drawn_joined(&self, own: &Spec) -> bool {
        let specs = || std::iter::once(own).chain(self.others.iter().map(|o| &o.spec));
        !(specs().all(|spec| spec.blend.is_none()) || (self.moving && !specs().any(|spec| spec.carve)))
    }

    /// How the form being edited is coloured, for colouring it a part at a
    /// time (see `tiles::Parts`): brick by brick what [`State::painted`]
    /// gives for it. `None` where a brick's colour depends on more than
    /// the brick and its shade: forms drawn joined, whose bricks are the
    /// join's, and a Bricks form, each of whose bricks has its own colour
    /// and may stand a unit off its cells. (Neither is large: a join is
    /// made again whole at any change, and placed bricks are placed by
    /// hand.)
    pub fn own_painter(&self) -> Option<Painter> {
        let spec = self.full_spec();
        if spec.form == Form::Bricks || self.drawn_joined(&spec) {
            return None;
        }
        Some(Painter::of(&self.built, &self.paint, self.bounds, self.place, &spec, self.waters()[0]))
    }

    /// [`State::painted`], waiting `patience_ms` for a join, for the forms `want` says yes to.
    fn painted_waiting(&self, patience_ms: f64, want: &dyn Fn(usize) -> bool) -> Vec<Painted> {
        let spec = self.full_spec();
        let forms: Vec<Shown> = std::iter::once((&self.built, &self.paint, self.bounds, self.place, &spec)).chain(self.others.iter().map(|i| (&i.built, &i.paint, i.bounds, i.place, &i.spec))).collect();
        // (room for them all at the start: grown as they came, a lawn's 1.5 million were copied over and over as the list doubled)
        let mut all = Vec::with_capacity(forms.iter().enumerate().filter(|(n, _)| want(*n)).map(|(_, form)| form.0.bricks.len()).sum());
        let colour_of = |form: usize, from: Option<usize>, brick: &CellBrick| colour_of(forms[form], from, brick);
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
        // brick whole, in `colour`. (Each put straight into `all`: returned
        // as a list of its own, a lawn of 1.5 million bricks was as many
        // lists made and thrown away.)
        let cut = |form: usize, brick: &CellBrick, colour: Option<crate::paint::Rgba>, at: [i32; 3], all: &mut Vec<Painted>| {
            let (built, paint, bounds, _, spec) = forms[form];
            let patterned = paint.mode == crate::paint::Mode::Pattern && built.shades.len() == built.bricks.len();
            if patterned || !matches!(paint.mode, crate::paint::Mode::Blend | crate::paint::Mode::Stripes) {
                return all.push((*brick, colour, form, at));
            }
            let (lo, hi) = bounds.unwrap_or(([0; 3], [1; 3]));
            let (axis, back) = grows_along(spec).unwrap_or((paint.axis.min(2), false));
            all.extend(paint.cut_along(brick, lo, hi, axis, back).into_iter().map(|(piece, colour)| (piece, colour, form, at)));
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
        if !self.drawn_joined(&spec) {
            for (form, &(built, paint, bounds, place, spec)) in forms.iter().enumerate().filter(|(n, _)| want(*n)) {
                // (any form but placed bricks as the view colours the form being edited a part at a time, so that the two are one: see `own_painter`)
                if spec.form != Form::Bricks {
                    let painter = Painter::of(built, paint, bounds, place, spec, None);
                    for (n, brick) in built.bricks.iter().enumerate() {
                        painter.paint(brick, built.shades.get(n).copied().unwrap_or(0), |piece, colour| all.push((piece, colour, form, place)));
                    }
                    continue;
                }
                for (n, brick) in built.bricks.iter().enumerate() {
                    cut(form, brick, colour_of(form, Some(n), brick), stands(form, Some(n)), &mut all);
                }
            }
            return all;
        }
        let (pieces, loose) = self.pieces(&forms, patience_ms);
        for (form, &shown) in forms.iter().enumerate().filter(|(n, _)| want(*n)) {
            for piece in pieces.iter().filter(|piece| piece.member == form && !piece.loose) {
                cut(form, &piece.brick, colour_of(form, piece.from, &piece.brick), stands(form, piece.from), &mut all);
            }
            // what is left of the cut bricks: as the join's thread coloured it, if by this paint
            let place = shown.3;
            match loose.get(form).and_then(|done| done.as_ref()).filter(|((paint, bounds), _)| paint == shown.1 && *bounds == shown.2) {
                Some((_, done)) => all.extend(done.iter().map(|(cell, colour)| (*cell, *colour, form, place))),
                None => all.extend(loose_joined(shown, pieces.iter().filter(|piece| piece.member == form)).into_iter().map(|(cell, colour)| (cell, colour, form, place))),
            }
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

    /// Open the mesh file at `path` (see `crate::import`). With `add`, or
    /// if the form being edited is not an Imported one, it is added to
    /// the workspace as a new form; otherwise it takes the place of the
    /// mesh of the form being edited, which keeps its size and settings.
    ///
    /// A file that cannot be read changes nothing, and why is said where
    /// a form's problem is said if the form is an Imported one, and in a
    /// notice otherwise.
    pub fn open_mesh(&mut self, path: &str, add: bool) {
        // (a path copied from a file manager comes in quotation marks)
        let opened = read_mesh(path.trim().trim_matches('"'));
        self.take_mesh(opened, add);
    }

    /// The second half of [`State::open_mesh`]: the mesh read, made a form.
    fn take_mesh(&mut self, opened: Result<OpenedMesh, brickloft_core::mesh::MeshError>, add: bool) {
        let (mesh, name, up, made) = match opened {
            Ok(opened) => opened,
            Err(why) if self.form == Menu::Imported && !add => return self.problem = Some(why.to_string()),
            Err(why) => return self.alert = Some(("Cannot open the mesh", why.to_string())),
        };
        self.toast = Some((format!("Opened a mesh of {} triangles{}", mesh.triangles(), if mesh.coloured() { ", with its colours" } else { "" }), None));
        // A mesh that looks made by a network from a picture trails scraps of ground and stray lumps, loose or on a
        // thread: it starts with pieces under a quarter of its length dropped. (Of its length as it is opened: the
        // setting is in microbricks, and is there to be changed.) Any other mesh starts with everything kept.
        let loose = if made { (USUAL_MESH_RADIUS / 2.0) as i32 } else { 0 };
        // (and with its surface smoothed, which takes off the bumps such a mesh is drawn with: see `brickloft_core::mesh::smooth`)
        let smooth = if made { brickloft_core::mesh::form::USUAL_SMOOTH } else { 0 };
        let import = brickloft_core::mesh::Import { name, up, smooth, mesh: Some(mesh), ..self.spec.import.clone() };
        if add || self.form != Menu::Imported {
            // As the editor starts a form, with a brick size chosen to keep within a budget. But with bricks priced at
            // nothing: a price buys a third fewer bricks for twice the discrepancy on a mesh (docs/algorithm.md, 7.13),
            // and closeness comes first.
            let mut spec = Spec { form: Form::Imported, radius: USUAL_MESH_RADIUS, fill: true, simplify: 0.0, grain: 0, import: brickloft_core::mesh::Import { fitter: Default::default(), loose, colours: brickloft_core::mesh::form::USUAL_COLOURS, ..import }, ..Spec::default() };
            spec.points = usual_points(Menu::Imported, half_height(Menu::Imported, &spec)).0;
            self.add_form(spec);
        } else {
            self.spec.import = brickloft_core::mesh::Import { loose: if made { loose.max(import.loose) } else { import.loose }, ..import };
            // (built behind the window, like any change to a mesh)
            self.build_ms = 4.0 * SLOW_BUILD_MS;
            self.built_from = None;
        }
        self.paint = crate::import::paint_of(&self.spec).unwrap_or_default();
        self.problem = None;
        self.scene += 1;
    }

    /// A file dropped on the window or pasted with Ctrl+V, whichever form
    /// is being edited: a prefab's forms are pasted, a mesh is opened as a
    /// new Imported form, and any other file is refused with a notice.
    /// (There is no pane for opening a file: these two gestures are the
    /// way in, so they take both kinds.)
    #[cfg(not(target_arch = "wasm32"))]
    pub fn take_file(&mut self, path: &std::path::Path) {
        let kind = path.extension().map(|e| e.to_string_lossy().to_ascii_lowercase()).unwrap_or_default();
        match kind.as_str() {
            "brz" => match crate::brz::read_any_file(path) {
                Ok((forms, None)) => {
                    self.record();
                    let count = forms.len();
                    self.paste(forms);
                    self.toast = Some((format!("Pasted {count} form{}", if count == 1 { "" } else { "s" }), None));
                }
                // A prefab made in the game: its bricks as Bricks forms, and
                // what was left out named, shown in the panel and kept in
                // the list of missing bricks (see `missing`).
                Ok((forms, Some(pasted))) => {
                    self.record();
                    self.paste(forms);
                    let mut said = pasted.message();
                    self.left_out = pasted.left_out.clone();
                    if !pasted.left_out.is_empty() {
                        let names: Vec<String> = pasted.left_out.iter().map(|l| l.0.clone()).collect();
                        #[cfg(not(target_arch = "wasm32"))]
                        match crate::missing::add(&names) {
                            Ok(()) => said.push_str(" Their names are kept in missing-bricks.txt."),
                            Err(why) => said.push_str(&format!(" Their names could not be kept: {why}.")),
                        }
                    }
                    if pasted.left_out.is_empty() && pasted.components == 0 && pasted.other_grids == 0 {
                        self.toast = Some((said, None));
                    } else {
                        self.alert = Some(("Pasted, with bricks left out", said));
                    }
                }
                Err(why) => self.alert = Some(("Cannot paste", why)),
            },
            "glb" | "obj" | "ply" => self.drop_mesh(path),
            _ => self.alert = Some(("Cannot open the file", format!("{} is not a prefab (.brz) or a mesh (.glb, .obj or .ply)", path.display()))),
        }
    }

    /// A mesh dropped or pasted: opened as a mesh. It becomes the mesh
    /// of the form being edited if that is an Imported form still waiting
    /// for its file, and a new form otherwise.
    ///
    /// The file is read on another thread, with a progress bar: a 10 MB
    /// file took a quarter of a second, so the largest that is read, 400
    /// MB, would take about ten. It is waited for here for as long as
    /// [`State::patience_ms`] says, so that a small file opens in the
    /// frame it was dropped in, and is otherwise made a form once it has
    /// been read ([`State::poll_opening`]).
    #[cfg(not(target_arch = "wasm32"))]
    pub fn drop_mesh(&mut self, path: &std::path::Path) {
        let waiting = self.form == Menu::Imported && self.spec.import.name.is_empty();
        let (answer_to, answer) = std::sync::mpsc::channel();
        let progress = Progress::new();
        progress.set_stage(brickloft_core::progress::Stage::Reading);
        let (theirs, at) = (progress.clone(), path.display().to_string());
        std::thread::spawn(move || {
            if let Ok(read) = brickloft_core::progress::run(&theirs, || read_mesh(&at)) {
                let _ = answer_to.send(read);
            }
        });
        let file = path.file_name().map_or_else(|| path.display().to_string(), |name| name.to_string_lossy().into_owned());
        let opening = Opening { file, add: !waiting, answer, progress, began_ms: crate::now_ms() };
        match opening.answer.recv_timeout(std::time::Duration::from_secs_f64(self.patience_ms.max(0.0) / 1000.0)) {
            Ok(read) => self.take_mesh(read, opening.add),
            Err(_) => self.opening = Some(opening),
        }
    }

    /// Do `work` on another thread, as a job named `name` whose Cancel is
    /// `cancel`: something a button writes out, whose answer is what to
    /// tell the player. Returns that answer if it came within
    /// [`State::patience_ms`], as it does for all but large forms;
    /// otherwise it is given by [`State::poll_chores`] when it comes.
    ///
    /// For a report, which builds the form again and measures it: nine
    /// tenths of a second for a tree three times its usual size, all of it
    /// with the window held. And for a copy to the clipboard, which writes
    /// a prefab of every brick: 80 milliseconds for 150,000 bricks, so a
    /// third of a second for a large landscape with its plants. A chore
    /// cancelled stops at its next piece of shared-out work, or, for a
    /// copy, before the clipboard is touched (see `brz::copy`).
    #[cfg(not(target_arch = "wasm32"))]
    pub fn chore(&mut self, name: String, cancel: crate::jobs::Cancel, work: impl FnOnce() -> String + Send + 'static) -> Option<String> {
        let (answer_to, answer) = std::sync::mpsc::channel();
        let progress = Progress::new();
        let theirs = progress.clone();
        std::thread::spawn(move || {
            if let Ok(said) = brickloft_core::progress::run(&theirs, work) {
                let _ = answer_to.send(said);
            }
        });
        match answer.recv_timeout(std::time::Duration::from_secs_f64(self.patience_ms.max(0.0) / 1000.0)) {
            Ok(said) => Some(said),
            Err(_) => {
                self.chores.push(Chore { name, began_ms: crate::now_ms(), progress, answer, cancel });
                None
            }
        }
    }

    /// What there is to say of the chores done since the last frame, each
    /// with its kind. Called once a frame.
    #[cfg(not(target_arch = "wasm32"))]
    pub fn poll_chores(&mut self) -> Vec<(crate::jobs::Cancel, String)> {
        let mut done = Vec::new();
        self.chores.retain(|chore| match chore.answer.try_recv() {
            Ok(said) => {
                done.push((chore.cancel, said));
                false
            }
            Err(std::sync::mpsc::TryRecvError::Empty) => true,
            Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                done.push((chore.cancel, format!("{} came to grief and did nothing", chore.name)));
                false
            }
        });
        done
    }

    /// Make a form of a mesh file read behind the window, once it has
    /// been. Returns whether one was. Called once a frame.
    #[cfg(not(target_arch = "wasm32"))]
    pub fn poll_opening(&mut self) -> bool {
        let Some(opening) = self.opening.take() else { return false };
        match opening.answer.try_recv() {
            Ok(read) => {
                self.take_mesh(read, opening.add);
                true
            }
            Err(std::sync::mpsc::TryRecvError::Empty) => {
                self.opening = Some(opening);
                false
            }
            // (its thread came to grief: said as a file that could not be read)
            Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                self.alert = Some(("Cannot open the mesh", format!("{} could not be read", opening.file)));
                false
            }
        }
    }

    /// Make the form an Imported one as it starts out: filled, at its
    /// usual size, with no bricks until a file is opened for it. A mesh
    /// already opened in this form before another form was chosen is kept.
    fn usual_import(&mut self) {
        usual_sizes(Menu::Imported, &mut self.spec, |_| false);
        let s = &mut self.spec;
        s.stretch = DVec3::ONE;
        // (bricks priced at nothing: see `open_mesh`)
        (s.stones, s.mosaic, s.simplify) = (None, None, 0.0);
        (self.built, self.bounds) = (Built::default(), None);
        self.build_ms = 4.0 * SLOW_BUILD_MS;
        self.built_from = None;
        if let Some(paint) = usual_paint(Menu::Imported, &self.spec) {
            self.paint = paint;
        }
    }

    /// A number the best-fit search may change: one coordinate of a point,
    /// the radius, or an arch's rise.
    fn tunable(&self, only: Option<Handle>) -> Vec<Tune> {
        // A form laid out has nothing to tune. A tree fits no better a cell
        // to one side, and each try would be a second's building; nor does a
        // maze, nor furniture, which is exact wherever it stands. Nor a mesh:
        // the search builds the form dozens of times over, and a mesh is
        // seconds a build.
        if self.form.laid_out() {
            return Vec::new();
        }
        let mut all = Vec::new();
        let wanted = |h: Handle| only.is_none_or(|o| o == h);
        for i in 0..self.spec.points.len() {
            for axis in 0..3 {
                // a coordinate the drag lock holds still stays still here too
                if wanted(Handle::Point(i)) && self.lock != Lock::Axis(axis) {
                    all.push(Tune::Point(i, axis));
                }
            }
        }
        if self.form.one_radius() && wanted(Handle::Radius) {
            all.push(Tune::Radius);
        }
        if self.has_rise() && wanted(Handle::Rise) {
            all.push(Tune::Rise);
        }
        all
    }

    fn tune(&mut self, what: Tune, by: f64) {
        match what {
            Tune::Point(i, axis) => self.spec.points[i][axis] += by,
            Tune::Radius => self.spec.radius = (self.spec.radius + by).clamp(0.5, self.handle_limit()),
            Tune::Rise => self.spec.rise = Some((self.arch_rise() + by).clamp(0.5, self.handle_limit())),
        }
    }

    /// How badly the current settings fit: the discrepancy as a share of the
    /// form's own volume. `None` if they do not build at all.
    fn misfit(&self) -> Option<f64> {
        let built = build(&fitted(self.most_cells, &self.full_spec())).ok()?;
        (built.solid > 0.0 && !built.bricks.is_empty()).then(|| built.error / built.solid)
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

    pub fn snap_best(&mut self, only: Option<Handle>) {
        let tunables = self.tunable(only);
        // a slow form gets one round, to be done in reasonable time
        let rounds = if self.build_ms > 60.0 { 1 } else { 3 };
        let tries: usize = tunables.iter().map(|t| self.steps(*t).len()).sum();
        self.search = Some(Search { tunables, rounds, round: 0, which: 0, step: 0, start: None, best: 0.0, at: self.spec.clone(), full: self.full_spec(), choice: None, improved: false, done: 0, total: 1 + rounds * tries, waited: false, progress: Progress::new(), began_ms: crate::now_ms() });
    }

    /// The amounts the search tries adding to one of its numbers.
    fn steps(&self, what: Tune) -> &'static [f64] {
        match what {
            // points sit on cell centres unless half steps are asked for
            Tune::Point(..) if !self.fine_snap => &[-1.0, 1.0],
            _ => &[-1.0, -0.5, 0.5, 1.0],
        }
    }

    /// How far a search under way has got, from 0 to 1; `None` if there is none.
    pub fn search_progress(&self) -> Option<f32> {
        self.search.as_ref().map(|s| s.done as f32 / s.total as f32)
    }

    /// Carry a search on for about `budget_ms`, and by one build at least.
    ///
    /// The frame in which a search is begun does none of it, so that the
    /// progress bar is on the screen before the first build, which for a
    /// large form is the first long wait.
    pub fn search_for(&mut self, budget_ms: f64, now_ms: impl Fn() -> f64) {
        if let Some(search) = self.search.as_mut().filter(|s| !s.waited) {
            search.waited = true;
            return;
        }
        let start = now_ms();
        while self.search_step() && now_ms() - start < budget_ms {}
    }

    /// Try one value (one build of the form). Returns whether there is more to do.
    fn search_step(&mut self) -> bool {
        let Some(mut s) = self.search.take() else { return false };
        // Anything changed by hand since the last step ends the search: what
        // it has measured was for a form that is no longer the one on screen.
        if self.full_spec() != s.full {
            return false;
        }
        let Some(start) = s.start else {
            // the first build is of the form as it stands, to have something to beat
            let Some(fit) = self.misfit() else { return false };
            (s.start, s.best, s.done) = (Some(fit), fit, 1);
            s.progress.reach(s.done as f64 / s.total as f64);
            let more = !s.tunables.is_empty();
            self.search = more.then_some(s);
            return more;
        };
        let what = s.tunables[s.which];
        let steps = self.steps(what);
        self.tune(what, steps[s.step]);
        // a clear gain only: never wander off for the sake of noise
        if let Some(fit) = self.misfit().filter(|f| *f < s.best * 0.97 - 1e-9) {
            s.best = fit;
            s.choice = Some(self.spec.clone());
        }
        self.spec = s.at.clone();
        s.done += 1;
        s.progress.reach(s.done as f64 / s.total as f64);
        s.step += 1;
        if s.step == steps.len() {
            // every value of this number tried: keep the best, go on to the next
            (s.step, s.which) = (0, s.which + 1);
            if let Some(spec) = s.choice.take() {
                self.spec = spec.clone();
                s.at = spec;
                s.full = self.full_spec();
                s.improved = true;
            }
            if s.which == s.tunables.len() {
                (s.which, s.round) = (0, s.round + 1);
                if !s.improved || s.round == s.rounds {
                    self.best_note = if s.best < start {
                        format!("Moved to a closer fit: discrepancy {:.1}% -> {:.1}%", start * 100.0, s.best * 100.0)
                    } else {
                        "This is already the best fit within a microbrick of here.".into()
                    };
                    return false;
                }
                s.improved = false;
            }
        }
        self.search = Some(s);
        true
    }

    /// Whether a best-fit search is under way.
    pub fn searching(&self) -> bool {
        self.search.is_some()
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

    /// Give the landscape being edited a climate, as the Climate list does:
    /// what Randomize plants, its ground's colours (the player's own
    /// replaced, with a note: see `paint::climate_colours`), and its pond
    /// frozen in Winter and thawed out of it (the setting, not the colours,
    /// is what the game is told). One list for all three (the user,
    /// 2026-11-20), where the colours were a list of their own.
    pub fn set_climate(&mut self, climate: brickloft_core::grass::land::Climate) {
        let was = self.spec.grass.climate;
        if let Some((paint, own)) = crate::paint::climate_colours(&self.paint, was, climate) {
            self.paint = paint;
            self.climate_note = own.then(|| (climate, format!("The ground was in colours of your own; it is now in the {} climate's.", climate.title())));
        }
        self.spec.grass.climate = climate;
        self.spec.grass.frozen = climate == brickloft_core::grass::land::Climate::Winter;
        self.scene += 1;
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
        let mosaic = |style: usize, stagger: i32| brickloft_core::pattern::Mosaic { style, size: 2, bevel: false, border: 0, seed: 1, mortar: true, sunk: false, stagger, upright: false, uneven: if brickloft_core::pattern::STYLES[style].name == "cobblestone" { [60, 60] } else { [0; 2] } };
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
            s.glass = (to == Texture::Glass).then_some(brickloft_core::glass::Glass::USUAL);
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
    fn lay_tree(&mut self) {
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
    fn tree_middle(&self) -> (DVec3, DVec3) {
        let p = &self.spec.points;
        let n = p.len() / 2;
        let along = if p.len() >= 2 { (p[(n + 1).min(p.len() - 1)] - p[n.saturating_sub(1)]).truncate().normalize_or_zero() } else { brickloft_core::DVec2::ZERO };
        let across = if along == brickloft_core::DVec2::ZERO { DVec3::X } else { DVec3::new(-along.y, along.x, 0.0) };
        (DVec3::new(p[n].x, p[n].y, p[0].z.floor()), across)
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

    /// Make the form a lawn as it starts out: its settings and its usual
    /// size, laid on its line, in grass's colours. The seed is kept, as a
    /// tree's is.
    ///
    /// A new lawn has cliffs where its ground is made steep, at the middle
    /// setting, and a few reeds round any water, until asked for more.
    /// MCP's lawn has neither unless asked: see `mcp_tools.json`.
    pub fn usual_landscape(&mut self) {
        let s = &mut self.spec;
        s.grass = brickloft_core::grass::Grass { seed: s.grass.seed, cliffs: 2, reeds: 2, rough: brickloft_core::grass::USUAL_ROUGH, river: brickloft_core::grass::RIVER.2, pond: brickloft_core::grass::RIVER.2, depth: brickloft_core::grass::DEPTH.2, curvy: brickloft_core::grass::USUAL_CURVY, ..Default::default() };
        usual_sizes(Menu::Landscape, s, |_| false);
        // (the range a lawn's touch saved without one is given: what every form starts with)
        s.pull_reach = Spec::default().pull_reach;
        lay_lawn(s);
        // (its dots stay on the ground)
        self.lock = Lock::Axis(2);
        self.paint = usual_paint(Menu::Landscape, &self.spec).unwrap_or_default();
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

    /// A tree's height.
    /// Whether the form is a plant in a pot, which fills a box (see
    /// `brickloft_core::tree::Pot::furniture`): not the climbing vine,
    /// which is in Potted but grown as a plant is.
    pub fn potted_box(&self) -> bool {
        self.spec.tree.pot.furniture(self.spec.tree.kind, self.spec.tree.seed, false).is_some()
    }

    pub fn tree_height(&self) -> f64 {
        let usual = if self.form == Menu::Landscape { brickloft_core::grass::USUAL_SIZE.0 } else { brickloft_core::tree::Tree::usual_size(self.spec.tree.kind).0 };
        self.spec.rise.unwrap_or(usual)
    }

    /// Whether the form is an arch on its two feet alone, which has a kind
    /// and a height; with more points it is a curve through them.
    pub fn has_rise(&self) -> bool {
        self.form == Menu::Arch && self.spec.points.len() == 2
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
}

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

    /// Whether a build of the form being edited is under way on another
    /// thread: its bricks on screen are of what it was a moment ago.
    pub fn fitting(&self) -> bool {
        self.behind.is_some()
    }

    /// Stop a build of the form being edited that is under way behind the
    /// window: before the form is set down among the others, as one owed
    /// its bricks (see [`State::as_item`]), or before it is changed here.
    ///
    /// It was built here and at once, which held the window for as long as
    /// a large form takes to build (seconds, for a tree a few times its
    /// usual size) with no progress bar, since the window does not draw
    /// while it waits. Owed, it is built behind the window with a bar.
    fn catch_up(&mut self) {
        if let Some(behind) = self.behind.take() {
            behind.progress.cancel();
        }
    }

    /// [`State::refresh`] for the window: a form that is slow to build is
    /// built on another thread, and its new bricks are shown when they are
    /// ready. Returns whether new bricks were put in place this time.
    ///
    /// Built here, as every form was, a slow form stopped the window for
    /// as long as it took: a lawn of sixty thousand bricks took half a
    /// second when grass was fitted, so each touch of the brush on it was
    /// a freeze, and a stroke of touches a run of them, several seconds
    /// together. (A lawn is laid out now, in a few milliseconds, and is
    /// built here: see `brickloft_core::grass`. A tree is still slow.) Now the window
    /// goes on drawing the bricks it has, and takes the new ones when the
    /// other thread sends them. One build at a time: a change made while
    /// one is under way waits for it, and is built next, so a run of
    /// changes costs the builds there was time for and not one for each.
    ///
    /// A form quick to build is still built here and now, since for it an
    /// answer a frame late is a lag where there was none. Which a form is
    /// goes by how long its last build took.
    ///
    /// The alternative was to build a slow form in pieces and only the
    /// pieces a change touches. That is particular to each kind of form;
    /// this keeps the window answering for every form, the ones not yet
    /// thought of among them.
    ///
    /// A build behind the window has a progress bar (see [`State::jobs`]),
    /// shown once it has run a quarter of a second. A form quick to build
    /// is built on another thread as well, and waited for here for as long
    /// as [`State::patience_ms`] says: an answer that comes in that time
    /// is taken in this same frame, as a build here would be, and one that
    /// does not is left to come behind the window. Built here, a form that
    /// had been quick and was then made slow at a stroke (a size typed in,
    /// 25,000 microbricks where it was 100) held the window for the whole
    /// of its first slow build, with no bar to say why, since the window
    /// does not draw while it waits.
    #[cfg(not(target_arch = "wasm32"))]
    pub fn refresh_behind(&mut self, now_ms: impl Fn() -> f64 + Copy) -> bool {
        let wanted = |state: &State| fitted(state.most_cells, &state.full_spec());
        let mut taken = false;
        if let Some(behind) = self.behind.take() {
            match behind.answer.try_recv() {
                Ok(result) => taken = self.take_behind(behind, result, now_ms),
                // still at it: nothing new, though a change of blend is still to be drawn
                Err(std::sync::mpsc::TryRecvError::Empty) => {
                    self.behind = Some(behind);
                    if self.blend_shown != (self.spec.blend, self.spec.carve) {
                        self.blend_shown = (self.spec.blend, self.spec.carve);
                        self.scene += 1;
                    }
                    return false;
                }
                // (a build that came to grief says nothing: the form is built again below)
                Err(std::sync::mpsc::TryRecvError::Disconnected) => {}
            }
        }
        let now = wanted(self);
        let owed = self.built.unmeasured && !self.busy;
        if self.built_from.as_ref() == Some(&now) && !owed {
            self.note_shown();
            return self.refresh(now_ms) || taken;
        }
        // (a mesh by way of the one place that remembers the last one built, here as it always was: see `import::built`)
        if now.form == Form::Imported && self.build_ms < SLOW_BUILD_MS {
            return self.refresh(now_ms) || taken;
        }
        if self.blend_shown != (self.spec.blend, self.spec.carve) {
            self.blend_shown = (self.spec.blend, self.spec.carve);
            self.scene += 1;
        }
        let quick = self.build_ms < SLOW_BUILD_MS;
        let (answer, progress) = build_elsewhere(now.clone(), !self.busy);
        let behind = Behind { of: now, started: now_ms(), loaded: self.loaded, answer, progress, began_ms: crate::now_ms() };
        if quick {
            if let Ok(result) = behind.answer.recv_timeout(std::time::Duration::from_secs_f64(self.patience_ms.max(0.0) / 1000.0)) {
                let taken = self.take_behind(behind, result, now_ms);
                // (and the joins settled, as a build here settles them: see `refresh`)
                return self.refresh(now_ms) || taken;
            }
        }
        self.behind = Some(behind);
        taken
    }

    /// Whether the form being edited has the bricks of what it now is, with
    /// no build of it under way and no join waited for: for `timing`, which
    /// counts a touch of the brush as shown once this is so.
    #[cfg(not(target_arch = "wasm32"))]
    pub fn built_as_asked(&self) -> bool {
        self.behind.is_none() && self.built_from.as_ref() == Some(&fitted(self.most_cells, &self.full_spec())) && self.joining.borrow().as_ref().map_or(true, |j| j.ready.is_some())
    }

    /// Put in place the bricks a build behind the window has sent, if they
    /// are still wanted. Returns whether they were.
    #[cfg(not(target_arch = "wasm32"))]
    fn take_behind(&mut self, behind: Behind, result: Result<Built, BuildError>, now_ms: impl Fn() -> f64) -> bool {
        let now = fitted(self.most_cells, &self.full_spec());
        // Not for another form than it was begun for; nor where
        // the form has since been built here for what it now is.
        // Otherwise it is put in place even if the form has
        // moved on again: nearer to it than what was there.
        if behind.loaded != self.loaded || (behind.of != now && self.built_from.as_ref() == Some(&now)) {
            return false;
        }
        match result {
            Ok(built) => {
                self.bounds = bounds_of(&built);
                self.built = built;
                self.problem = None;
                self.join_where_touching([0; 3], false);
            }
            Err(e) => self.fail(e),
        }
        self.build_ms = now_ms() - behind.started;
        self.built_from = Some(behind.of);
        self.note_shown();
        self.scene += 1;
        true
    }

    /// Note how far a landscape just built grew and how deep it is dug
    /// (see [`State::reach`]): the lawn it was built from is the one kept,
    /// so asking costs nothing. (Not for a build that failed: its lawn was
    /// never made, and asking would make it.)
    fn note_reach(&mut self) {
        // Once for each build. `note_shown` is called at every frame in
        // which nothing is new, and a lawn too large to be kept whole
        // (`brickloft_core::grass::kept`, over 192 MB: a lawn 1000 cells by
        // 800 is) was laid out again on the window's thread to be asked,
        // 100 to 130 ms at every frame (docs/performance.md, "Step 0").
        if self.reach_from.as_ref().is_some_and(|(from, fine)| *from == self.built_from && *fine == self.problem.is_none()) {
            return;
        }
        self.reach_from = Some((self.built_from.clone(), self.problem.is_none()));
        self.reach = self.built_from.as_ref().filter(|spec| spec.form == Form::Landscape && self.problem.is_none()).and_then(|spec| {
            // (and of the ground the build kept, where it is: a lawn too large to keep whole keeps its ground alone, and
            // was laid out again whole to be asked, 150 to 200 ms of the window's thread at every touch of the Blades lawn 1000 by 800)
            let g = brickloft_core::spec::kept_lawn_ground(spec).or_else(|| brickloft_core::spec::lawn(spec).map(|lawn| lawn.ground.clone()))?;
            Some((g.grown(), g.dug(), (0..spec.points.len()).map(|i| edge_from(&spec.points, i, &g)).collect()))
        });
    }

    /// Why a landscape's ground is not as deep as the brush dug it: dug
    /// deeper than its **Max depth**, it stands at that depth, and the
    /// landscape grows no further than that depth over the slope (the
    /// user's rule, 2026-11-19: a setting that holds back what was asked
    /// says what was built and why). `None` while nothing is held back.
    /// [`on_studs`] for the form being edited, whose spec says what it is
    /// only once it is built (`State::full_spec`): the menu says now.
    pub fn on_studs(&self, place: [i32; 3]) -> [i32; 3] {
        on_studs(&Spec { form: self.form_for(self.form), grass: self.spec.grass, ..Spec::default() }, place)
    }

    /// Why a landscape of studded plates is off the world's stud grid, if
    /// it is: one saved or placed before it was plated, standing a few units
    /// off. Said beside Style (the user's rule, 2026-11-19: a setting that
    /// is not as asked says so), and a move puts it right.
    /// Why the River width is not what was asked, while it is still the
    /// width it was set to (see [`plates_river`]).
    pub fn river_note(&self) -> Option<&str> {
        let grass = &self.spec.grass;
        self.river_note.as_ref().filter(|(at, _)| *at == grass.river && grass.style.plated() && self.form == Menu::Landscape).map(|(_, note)| note.as_str())
    }

    pub fn studs_note(&self) -> Option<String> {
        let at = self.on_studs(self.place);
        (at != self.place).then(|| format!("Its plates are on its own grid, {} off the world's studs (each stud 10 units across, each plate 4 up), so they do not line up with studded bricks laid beside it. Move it a little and it goes onto the studs.", describe_off(self.place, at)))
    }

    pub fn depth_note(&self) -> Option<String> {
        let (grown, dug, _) = self.reach.as_ref().filter(|_| self.form == Menu::Landscape)?;
        let (grown, dug) = (*grown, *dug);
        let most = self.spec.grass.clamped().depth;
        let grows = if grown > 0.0 { format!(", and the landscape grows no further than {grown:.0} past its dots") } else { String::new() };
        (dug > most as f64).then(|| format!("The brush digs {dug:.0} below the level; Max depth is {most}, so the ground stops at {most}{grows}. Raise Max depth to dig deeper."))
    }

    /// Note the form being edited as its bricks show it, if they are of
    /// what it now is: what a Cancel puts it back to (see [`State::cancel`]).
    fn note_shown(&mut self) {
        self.note_reach();
        let now = (self.full_spec(), self.paint.clone(), self.place);
        if self.built_from.as_ref() == Some(&fitted(self.most_cells, &now.0)) && self.problem.is_none() && self.shown.as_ref() != Some(&now) {
            self.shown = Some(now);
        }
    }

    /// The work under way, each with its progress bar (see `jobs`): a
    /// build of the form being edited behind the window, the forms set
    /// down without bricks being built, and a search for the best fit.
    pub fn jobs(&self) -> Vec<crate::jobs::Job> {
        use crate::jobs::{Cancel, Job};
        let mut jobs = Vec::new();
        if let Some(behind) = &self.behind {
            jobs.push(Job { name: format!("Building {}", named(&behind.of)), began_ms: behind.began_ms, progress: behind.progress.clone(), cancel: Some(Cancel::Build) });
        }
        if let Some(planting) = &self.planting {
            let left = self.owed();
            let plants = self.others.iter().filter(|item| item.owed).all(|item| item.spec.form == Form::Tree);
            let name = format!("Building the {} ({} of {})", if plants { "plants" } else { "forms" }, (planting.total.saturating_sub(left) + 1).min(planting.total), planting.total);
            // (Cancel takes the Randomize back, which only the workspace as it left it can be)
            let cancel = self.randomized.as_ref().filter(|after| **after == self.snapshot()).map(|_| Cancel::Plants);
            jobs.push(Job { name, began_ms: planting.began_ms, progress: planting.progress.clone(), cancel });
        }
        if let Some(search) = &self.search {
            jobs.push(Job { name: "Finding the best fit".into(), began_ms: search.began_ms, progress: search.progress.clone(), cancel: Some(Cancel::Search) });
        }
        #[cfg(not(target_arch = "wasm32"))]
        if let Some(opening) = &self.opening {
            jobs.push(Job { name: format!("Opening {}", opening.file), began_ms: opening.began_ms, progress: opening.progress.clone(), cancel: Some(Cancel::Mesh) });
        }
        #[cfg(not(target_arch = "wasm32"))]
        for chore in &self.chores {
            jobs.push(Job { name: chore.name.clone(), began_ms: chore.began_ms, progress: chore.progress.clone(), cancel: Some(chore.cancel) });
        }
        // (a join cannot be stopped and leave the forms as they were: it is the moving of a form into another that made it, which Ctrl + Z takes back)
        #[cfg(not(target_arch = "wasm32"))]
        if let Some(joining) = self.joining.borrow().as_ref().filter(|j| j.ready.is_none()) {
            jobs.push(Job { name: "Joining the forms".into(), began_ms: joining.began_ms, progress: joining.progress.clone(), cancel: None });
        }
        jobs
    }

    /// Stop a job under way (see `jobs::Cancel`), leaving the workspace
    /// as it was before the job began. Returns what was done, or why
    /// nothing was.
    ///
    /// - A build of the form being edited: the build is stopped, and the
    ///   form is put back to what its bricks on screen are of, with its
    ///   colours and place then. A build behind the window may be for a
    ///   change made while an earlier build was under way, and the bricks
    ///   on screen are older than either: all those changes are taken
    ///   back together. The change is not left as a step to undo, since a
    ///   step that brought back what was cancelled would build it again.
    ///   Keeping the change with its old bricks was the other way, and
    ///   left the panel saying one size while the view showed another.
    /// - The plants a Randomize set down: the Randomize is taken back,
    ///   as Ctrl + Z would, if nothing has changed since.
    /// - A search for the best fit: it stops, and the form is as it was
    ///   before the search began.
    pub fn cancel(&mut self, what: crate::jobs::Cancel) -> Result<String, String> {
        use crate::jobs::Cancel;
        match what {
            Cancel::Build => {
                let behind = self.behind.take().ok_or("nothing is being built")?;
                behind.progress.cancel();
                let Some((spec, paint, place)) = self.shown.clone() else { return Ok("Stopped the build; the form keeps its change, since it has had no bricks before".into()) };
                // (the bricks in hand are those of what it is put back to, unless something since has taken them, as an undo does: then they are built again)
                let still = self.built_from.as_ref() == Some(&fitted(self.most_cells, &spec));
                // (put back as `restore` puts a form back, keeping how long it takes to build: it is still a slow form)
                let (ms, bricks, bounds) = (self.build_ms, std::mem::take(&mut self.built), self.bounds);
                self.load_spec(spec);
                (self.paint, self.place, self.build_ms, self.built, self.bounds) = (paint, place, ms, bricks, bounds);
                self.built_from = still.then(|| fitted(self.most_cells, &self.full_spec()));
                self.problem = None;
                self.forget_change();
                self.scene += 1;
                Ok(format!("Stopped building {}, and put it back as it was", named(&behind.of)))
            }
            Cancel::Plants => {
                let after = self.randomized.take().ok_or("no Randomize is being built")?;
                if after != self.snapshot() {
                    return Err("the workspace has changed since the Randomize, so it is not taken back: Ctrl + Z does that".into());
                }
                if let Some(owed) = self.owed.take() {
                    owed.progress.cancel();
                }
                self.planting = None;
                self.undo();
                // (a step that brought the plants back would build them all again)
                self.redone.pop();
                Ok("Took back the Randomize".into())
            }
            Cancel::Search => {
                let search = self.search.take().ok_or("no search is under way")?;
                self.spec = search.at;
                self.best_note = "The search for the best fit was stopped; the form is as it was.".into();
                Ok("Stopped the search for the best fit".into())
            }
            #[cfg(not(target_arch = "wasm32"))]
            Cancel::Mesh => {
                let opening = self.opening.take().ok_or("no mesh is being opened")?;
                // (it stops before the file is copied into the imports folder, if it has not got that far: see `import::adopt`)
                opening.progress.cancel();
                Ok(format!("Stopped opening {}", opening.file))
            }
            #[cfg(target_arch = "wasm32")]
            Cancel::Mesh => Err("no mesh is being opened".into()),
            #[cfg(not(target_arch = "wasm32"))]
            Cancel::Report | Cancel::Copy => {
                let at = self.chores.iter().position(|chore| chore.cancel == what).ok_or("nothing of that is being written")?;
                let chore = self.chores.remove(at);
                chore.progress.cancel();
                Ok(format!("Stopped: {}", chore.name.to_lowercase()))
            }
            #[cfg(target_arch = "wasm32")]
            Cancel::Report | Cancel::Copy => Err("nothing of that is being written".into()),
        }
    }

    /// Forget a change that has been put back: the workspace is now as it
    /// was at the last step noted for undoing, which is taken off again.
    fn forget_change(&mut self) {
        let now = self.snapshot();
        if self.undone.last() == Some(&now) {
            self.undone.pop();
        }
        self.noted = now;
    }

    /// Build again if anything changed since the last build. Returns whether it did.
    pub fn refresh(&mut self, now_ms: impl Fn() -> f64) -> bool {
        let rebuilt = self.rebuild(now_ms);
        // Joined forms are settled once the form being edited has been
        // built, since where a form lines up goes by where its bricks are:
        // before, a workspace just opened was settled against the bricks
        // of the form the editor starts with, and a form half a microbrick
        // off stayed there until the next frame.
        // (outside a drag, which settles the form it moves as it goes, and says nothing: see `move_by`)
        if !self.busy && self.built_from.is_some() && self.settle_joins([0; 3]) {
            self.toast = Some(("Moved a joined form a little, so that its bricks line up with those of the form it joins".to_string(), None));
        }
        rebuilt
    }

    /// The width an order is chosen by and the order chosen: a pillar's
    /// diameter and order, an arch's thinner side and its column's. For
    /// furniture, whose one fallback so far is a bench's bevelled cushions
    /// laid flat where ramps are turned off, whether ramps are on (1) or
    /// off (0): the note goes once they are turned on.
    pub fn order_and_width(&self) -> (f64, Option<brickloft_core::pillar::Order>) {
        match self.form {
            Menu::Pillar => (2.0 * self.spec.radius, Some(self.spec.pillar.order)),
            Menu::Arch => (self.spec.thick.min(self.spec.depth as f64), self.spec.legs.and_then(|l| l.column)),
            Menu::Furniture => (self.spec.wedges as i32 as f64, None),
            _ => (0.0, None),
        }
    }

    /// The note of [`State::fallback`], while the width and the order are
    /// still those it was said for; a note of glass's is
    /// [`State::glass_note`].
    pub fn fallback_note(&self) -> Option<&str> {
        let (width, order) = self.order_and_width();
        self.fallback.as_ref().filter(|(_, w, o, glass)| *w == width && *o == order && glass.is_none()).map(|(note, ..)| note.as_str())
    }

    /// Why the form's glass was set to what is built, where it could not be
    /// built as chosen (see `brickloft_core::glass::settle`), while the
    /// form's size and its glass's kind and subject are as they were when
    /// it was said: a stained form's Subject set to Geometric on a face too
    /// small for a picture keeps its note until the face or the subject
    /// changes, and then it goes.
    pub fn glass_note(&self) -> Option<&str> {
        let key = self.glass_key();
        self.fallback.as_ref().filter(|(.., glass)| glass.as_ref() == Some(&key)).map(|(note, ..)| note.as_str())
    }

    /// What a note of glass's was said for: whatever sizes a form's face
    /// and whether it can be glazed (its points, its sizes, filled or a
    /// tube), and its glass's kind and subject, written out. A few dozen
    /// characters a frame, where measuring the face again would build the
    /// form's outline.
    pub fn glass_key(&self) -> String {
        let s = &self.spec;
        format!("{:?} {:?} {} {} {:?} {} {} {} {:?} {:?}", s.form, s.points, s.radius, s.stretch, s.rise, s.thick, s.depth, s.fill as u8 + 2 * s.tube as u8, s.legs.is_some(), s.glass.map(|g| (g.kind, g.subject)))
    }

    /// Set a pillar's order, or an arch's column, to the order it will be
    /// built as, where the form is too thin for the one chosen, and keep
    /// the reason to show (the user, 2026-11-19). Asked of the form as it
    /// is built, before it is.
    pub fn settle_orders(&mut self) {
        let mut full = self.full_spec();
        let (glass, fill) = (full.glass, full.fill);
        if let Some(note) = brickloft_core::spec::settle_orders(&mut full) {
            self.spec.pillar = full.pillar;
            self.spec.furniture = full.furniture;
            self.spec.glass = full.glass;
            // (a glazed ring's Fill, ticked: see `brickloft_core::glass::settle`)
            self.spec.fill = full.fill;
            // (the column, and a tube's plinth and impost, which it has none of: see `brickloft_core::spec::legs::settle`; not the ground, which the editor keeps)
            if let (Some(legs), Some(settled)) = (&mut self.spec.legs, full.legs) {
                (legs.column, legs.impost, legs.plinth) = (settled.column, settled.impost, settled.plinth);
            }
            let (width, order) = self.order_and_width();
            // (a note of glass's is kept with what it was said for: see `glass_note`)
            let glassy = (full.glass != glass || full.fill != fill).then(|| self.glass_key());
            // Its glass taken off (a spline that cannot be glazed), the form
            // goes back to the plain colour, as one whose texture is taken
            // off in the panel does, unless the colours are the player's own.
            let glass_colours = ["glass", "stained glass"].iter().any(|t| crate::paint::palettes(t).iter().any(|set| self.paint.colours == *set));
            if glass.is_some() && full.glass.is_none() && self.paint.mode == crate::paint::Mode::Pattern && glass_colours {
                self.paint = crate::paint::Paint::default();
            }
            self.fallback = Some((note, width, order, glassy));
        }
    }

    /// Say why the form being edited could not be built: in words beside
    /// the slider that made it so, and over the view once the change has
    /// settled (see [`State::settle_failure`]).
    fn fail(&mut self, e: BuildError) {
        let said = e.to_string();
        self.failed = Some((said.clone(), e));
        self.problem = Some(said);
    }

    /// Raise the popup for a build that failed, once the change that made
    /// it fail has settled: not while a slider or a dot is being dragged,
    /// nor while the change is still being built behind the window, and
    /// not again for the same failure. Called once a frame.
    ///
    /// Said in red under the controls alone, as it was, a failure was
    /// missed (the user, 2026-11-19: "A popup should at least be shown
    /// rather than hiding an error in red text at the bottom of the UI").
    /// Raised at every failed build, a drag through sizes that cannot be
    /// built would raise it at every frame. The words of the failure are
    /// what is remembered, so a failure that changes (a larger form, so
    /// more cells) is shown again once the drag ends, and one the form has
    /// been built since is shown again if it comes back. A build stopped by
    /// the user's own Cancel sends no answer and sets no failure, so it
    /// raises nothing.
    pub fn settle_failure(&mut self) {
        let Some(problem) = self.problem.clone() else {
            self.failure_shown = None;
            return;
        };
        #[cfg(not(target_arch = "wasm32"))]
        let building = self.behind.is_some();
        #[cfg(target_arch = "wasm32")]
        let building = false;
        if self.busy || building || self.failure_shown.as_ref() == Some(&problem) {
            return;
        }
        let failed = self.failed.as_ref().filter(|(said, _)| *said == problem).map(|(_, e)| e);
        self.failure = Some(Failure::of(&self.full_spec(), failed, &problem, self.most_cells));
        self.failure_shown = Some(problem);
    }

    /// The panel's line counting the form's bricks by shape, counted once
    /// for each build and not at every frame.
    ///
    /// Counted at every frame, it went over the bricks ten times, once for
    /// each shape: some 80 ms of each frame for an oak 400 tall (250,000
    /// bricks) in a debug build, whose own code is not optimised, and the
    /// panel is laid out twice in some frames. The window then drew five
    /// frames a second, and a progress bar over it stood still between
    /// them (the user, 2026-11-19: "The progress bar keeps getting stuck
    /// when I set the OakTree to 350 to 400 height").
    pub fn brick_tally(&mut self) -> &str {
        use brickloft_core::shapes::{shape_info, Kind};
        let key = (self.built_from.clone(), self.built.bricks.len(), self.built.unmeasured);
        if self.tally.as_ref().is_none_or(|(was, _)| *was != key) {
            // (one pass, each brick counted under its shape)
            let shapes = [Kind::Cube, Kind::Ramp, Kind::Tet, Kind::Cut, Kind::Hip, Kind::Inner, Kind::HalfOuter, Kind::HalfInner, Kind::HalfInnerInv];
            let (mut count, mut special) = ([0usize; 9], 0);
            for b in &self.built.bricks {
                if b.is_special() {
                    special += 1;
                } else if let Some(at) = shape_info(b.mask).and_then(|s| shapes.iter().position(|k| *k == s.kind)) {
                    count[at] += 1;
                }
            }
            // (the pole, round and octagonal bricks named only where a form has some: most have none, and a line of noughts says nothing)
            let round = if special > 0 { format!(", {special} poles, round and octagonal bricks") } else { String::new() };
            let line = format!("{} bricks: {} cubes, {} ramps, {} tetrahedra, {} cut cubes, {} hips, {} inner corners, {} half corners{round}", self.built.bricks.len(), count[0], count[1], count[2], count[3], count[4], count[5], count[6] + count[7] + count[8]);
            self.tally = Some((key, line));
        }
        self.tally.as_ref().map_or("", |(_, line)| line.as_str())
    }

    /// [`State::refresh`], less the settling of joined forms.
    fn rebuild(&mut self, now_ms: impl Fn() -> f64) -> bool {
        self.settle_orders();
        // A change of blend changes no brick of the form itself, so nothing
        // is built for it, but the join is other bricks and the view must
        // draw them.
        if self.blend_shown != (self.spec.blend, self.spec.carve) {
            self.blend_shown = (self.spec.blend, self.spec.carve);
            self.scene += 1;
        }
        // (the angle of its grid changes nothing about how a form is fitted, nor does what it is joined to)
        let spec = fitted(self.most_cells, &self.full_spec());
        // Built while something was being dragged, a form is left unmeasured
        // (see `brickloft_core::spec::build_as`): once the mouse is let go it is
        // built again, measured this time.
        let owed = self.built.unmeasured && !self.busy;
        if self.built_from.as_ref() == Some(&spec) && !owed {
            return false;
        }
        let start = now_ms();
        // (a mesh by way of the one place that remembers the last one built: see `import::built`)
        let result = if spec.form == Form::Imported { crate::import::try_built(&spec) } else { brickloft_core::spec::try_build(&spec, !self.busy, brickloft_core::par::Threads::available()) };
        match result {
            Ok(built) => {
                // worked out once per build, not once per frame
                self.bounds = bounds_of(&built);
                self.built = built;
                self.problem = None;
                self.join_where_touching([0; 3], false);
            }
            // keep showing the last good build under the message
            Err(e) => self.fail(e),
        }
        self.build_ms = now_ms() - start;
        self.built_from = Some(spec);
        self.note_shown();
        true
    }

    pub fn arch_rise(&self) -> f64 {
        let p = &self.spec.points;
        self.spec.rise.unwrap_or_else(|| ARCHES[self.arch].1.default_rise(p[0].distance(p[1]) / 2.0))
    }

    /// The direction the radius handle sits in, from the centre.
    fn radius_dir(&self) -> DVec3 {
        match self.form {
            Menu::Circle => Circle::axis_aligned(DVec3::ZERO, 1.0, self.spec.plane.min(2)).u,
            // along a mesh's longest side, which is the side its size is the length of
            Menu::Imported => self.spec.import.mesh.as_ref().map_or(DVec3::X, |mesh| DVec3::AXES[(0..3).max_by(|a, b| mesh.half[*a].total_cmp(&mesh.half[*b]).then(b.cmp(a))).unwrap_or(0)]),
            Menu::Arch | Menu::Spline | Menu::Sphere | Menu::Revolve | Menu::Pyramid | Menu::Cube | Menu::Plant | Menu::Landscape | Menu::Furniture | Menu::Maze | Menu::Pillar | Menu::Bricks => DVec3::X,
        }
    }

    /// Turn the form being edited a quarter turn about x, y or z, or with
    /// `back`, a quarter turn the other way.
    pub fn turn(&mut self, axis: usize, back: bool) {
        use brickloft_core::shapes::{compose, quarter};
        // (placed bricks are turned themselves, the picked or else all of them: a turn of the form would make bricks the game has not got)
        if self.is_bricks() {
            let kept = self.selected.clone();
            if self.selection().is_empty() {
                self.selected = (0..self.spec.bricks.len()).collect();
            }
            if let Err(why) = self.turn_bricks(axis, back) {
                self.toast = Some((why, None));
            }
            self.selected = kept;
            return;
        }
        for _ in 0..if back { 3 } else { 1 } {
            self.spec.turned = compose(self.spec.turned, quarter(axis));
        }
    }

    /// The rings the form's grid is turned by: their middle and how wide
    /// they are, which is as long as the arrows that move it.
    ///
    /// They stand at the middle of everything on the grid, which is what
    /// they turn, wherever the arrows are: those stand at the middle of
    /// the forms they move.
    pub fn rings(&self) -> Option<(DVec3, f64)> {
        let (lo, hi) = self.grid_box()?;
        Some((out_of_grid(&self.spec, (lo + hi) / 2.0), self.gizmo()?.1[0]))
    }

    /// What the bricks drawn for the form being edited depend on, and what
    /// those of all the others do: the view keeps the two apart and makes
    /// again only the one whose answer here has changed (see `lib.rs`).
    ///
    /// The form being edited is drawn where it stands by one move of all
    /// its bricks together, so where it stands, and its grid's place and
    /// angle, are no part of what its bricks depend on: dragging it makes
    /// nothing again. Forms joined on purpose are bricks of each other's
    /// making, so while any is joined both answers change with every change
    /// to the workspace.
    pub fn drawn_from(&self) -> (DrawnFrom, Vec<DrawnFrom>) {
        // (not while a form is dragged, when joined forms are drawn each as its own: see `painted`)
        let apart = self.moving && !self.spec.carve && !self.others.iter().any(|o| o.spec.carve);
        let joined = (!apart && (self.spec.blend.is_some() || self.others.iter().any(|o| o.spec.blend.is_some()))).then_some(self.scene);
        let own = (Spec { grid: LEVEL, grid_at: [0.0; 3], ..self.full_spec() }, self.paint.clone(), [0; 3], false, self.built.bricks.len(), self.built.unmeasured, joined, self.built_from.clone());
        // (the others' bricks are made with them, and are never behind them)
        let rest = self.others.iter().map(|o| (o.spec.clone(), o.paint.clone(), o.place, o.picked, o.built.bricks.len(), o.built.unmeasured, joined, None)).collect();
        (own, rest)
    }

    /// Each form's grid, the one being edited first: where it is, and its angle.
    pub fn grids(&self) -> Vec<([f64; 3], [f64; 4])> {
        std::iter::once((self.spec.grid_at, self.spec.grid)).chain(self.others.iter().map(|o| (o.spec.grid_at, o.spec.grid))).collect()
    }

    /// The angle of the cursor's ray round ring `axis`: where the ray meets
    /// the ring's plane, as an angle about the ring's middle. `None` if the
    /// ring is seen edge on.
    fn round_ring(&self, axis: usize, about: DVec3, origin: DVec3, dir: DVec3) -> Option<f64> {
        let normal = DVec3::AXES[axis];
        let facing = dir.dot(normal);
        if facing.abs() < 0.05 {
            return None;
        }
        let out = origin + dir * ((about - origin).dot(normal) / facing) - about;
        let (a, b) = [(1, 2), (2, 0), (0, 1)][axis];
        Some(out[b].atan2(out[a]))
    }

    /// Take hold of ring `axis` where the cursor's ray passes it. Returns
    /// whether it could be.
    pub fn hold_ring(&mut self, axis: usize, origin: DVec3, dir: DVec3) -> bool {
        let Some((lo, hi)) = self.grid_box() else { return false };
        let middle = (lo + hi) / 2.0;
        let about = out_of_grid(&self.spec, middle);
        self.spin_from = self.round_ring(axis, about, origin, dir).map(|angle| (angle, self.spec.grid, about, middle));
        self.spin_from.is_some()
    }

    /// Whether the form being edited is an arch standing at an angle to its
    /// grid: its two ends differ along both x and y. Such an arch lies in no
    /// plane of the grid, so no flat outline can be fitted to it and it is
    /// fitted cell by cell, which comes out stepped.
    pub fn askew(&self) -> bool {
        let p = &self.spec.points;
        self.form == Menu::Arch && p.len() >= 2 && p[0].x != p[p.len() - 1].x && p[0].y != p[p.len() - 1].y
    }

    /// Turn the grid of an arch that is [`State::askew`] so that the arch
    /// runs along the grid's x, where it stands: its first foot stays where
    /// it is in the world, the other as near as half a microbrick allows,
    /// and it is then fitted as a flat outline. Returns whether it was done.
    ///
    /// Bricks cannot be turned on a grid, so an arch across a grid's
    /// diagonal cannot be made smooth on it. A grid can stand at any
    /// angle, though, and the bricks on it are fitted as if it were level.
    /// So the arch is given a grid of its own, turned about the upright by
    /// the angle the arch stood at, and the arch's points are turned back
    /// by as much within it.
    pub fn line_up(&mut self) -> bool {
        // (a form given quarter turns has its points in another frame: left alone)
        if !self.askew() || self.spec.turned != brickloft_core::shapes::UPRIGHT as u8 {
            return false;
        }
        let (first, last) = (self.spec.points[0], self.spec.points[self.spec.points.len() - 1]);
        let angle = (last.y - first.y).atan2(last.x - first.x);
        let stands = self.standing();
        let held = out_of_grid(&self.spec, first + stands);
        // every point about the first foot, turned back in plan and set on the half-cell grid
        let back = |v: DVec3| DVec3::new(v.x * angle.cos() + v.y * angle.sin(), v.y * angle.cos() - v.x * angle.sin(), v.z);
        for p in self.spec.points.iter_mut() {
            let turned = first + back(*p - first);
            *p = DVec3::new(snap(turned.x), first.y, snap(turned.z));
        }
        // a grid of its own, unless it has one to itself already
        if self.others.iter().any(|o| o.spec.on_grid == self.spec.on_grid) {
            self.spec.on_grid = self.next_grid();
        }
        // about the upright within the grid first, then the grid's own angle
        self.spec.grid = turns(about(2, angle), self.spec.grid);
        self.spec.grid_at = (held - turned_way(self.spec.grid, first + stands, false)).to_array();
        self.lock = Lock::Axis(1); // it stays in its upright plane
        self.built_from = None;
        self.scene += 1;
        true
    }

    /// Put the grid being edited back on the world's grid, level, about
    /// where its middle is, to the nearest unit.
    pub fn level(&mut self) {
        let Some((lo, hi)) = self.grid_box() else { return };
        let middle = (lo + hi) / 2.0;
        let gone = ((out_of_grid(&self.spec, middle) - middle) * 2.0).round();
        let by = [gone.x as i32, gone.y as i32, gone.z as i32];
        let on = self.spec.on_grid;
        self.place = [0, 1, 2].map(|k| self.place[k] + by[k]);
        for other in self.others.iter_mut().filter(|o| o.spec.on_grid == on) {
            other.place = [0, 1, 2].map(|k| other.place[k] + by[k]);
        }
        self.set_grid(LEVEL, [0.0; 3]);
    }

    /// The dots as they are seen: where the form's dots are once it has
    /// been turned by quarter turns, and its grid by whatever angle.
    pub fn handles(&self) -> Vec<(Handle, DVec3)> {
        let (turn, standing) = (brickloft_core::spec::Turn::of(&self.spec.snapped()), self.standing());
        self.dots().into_iter().map(|(h, at)| (h, out_of_grid(&self.spec, turn.point(at - standing) + standing))).collect()
    }

    /// The dots of the form as it is fitted, before it is turned: where
    /// dragging works, since the form's points and sizes are kept that way.
    fn dots(&self) -> Vec<(Handle, DVec3)> {
        let p = &self.spec.points;
        // (a Bricks form's point is not read, and has no dot: its bricks are where they are)
        // (a landscape's dots where its edge is, the foot of the slope grown round it: see `State::grown_out`)
        let mut all: Vec<(Handle, DVec3)> = p.iter().enumerate().filter(|_| !self.is_bricks()).map(|(i, q)| (Handle::Point(i), *q + self.grown_out(i))).collect();
        // a touch on grass's ground, the only added points there are, is shown on the ground as that touch left it at its middle: for a push, as high as it pushed
        all.extend(self.spec.pulls.iter().enumerate().map(|(i, (at, by))| (Handle::Pull(i), *at + DVec3::Z * by.z)));
        let standing = self.standing();
        match self.form {
            // the sides of the brick picked, those it may be resized along (see `brick_sides`); first, since a Bricks form's points are not read and a paste may give it none
            Menu::Bricks => all.extend(self.brick_sides()),
            _ if p.is_empty() => {}
            // (a curve through points has no dot but its points)
            Menu::Arch if p.len() != 2 => {}
            Menu::Spline | Menu::Revolve => {}
            Menu::Arch => all.push((Handle::Rise, (p[0] + p[1]) / 2.0 + DVec3::Z * self.arch_rise())),
            Menu::Circle | Menu::Sphere | Menu::Pyramid => all.push((Handle::Radius, p[0] + self.radius_dir() * self.spec.radius)),
            // A pillar: its radius at its foot, and its height at the top of
            // its capital (over the pedestal, under the entablature). A
            // colonnade's dots are on the pillar at its middle.
            Menu::Pillar => {
                let foot = DVec3::new(p[0].x, p[0].y, p[0].z.floor());
                let (pedestal, height) = self.pillar_height();
                all.push((Handle::Radius, foot + DVec3::Z * (pedestal + 0.5) + self.radius_dir() * self.spec.radius));
                all.push((Handle::Rise, foot + DVec3::Z * (pedestal + height)));
            }
            // A mesh: one dot at the end of its longest side, for its size.
            // Its point is its foot, so the dot is the mesh's radius out
            // from the middle of its box, which is half its height up.
            Menu::Imported => {
                let up = self.spec.import.mesh.as_ref().map_or(0.0, |mesh| 2.0 * self.spec.radius * mesh.half.z);
                all.push((Handle::Radius, DVec3::new(p[0].x, p[0].y, p[0].z.floor() + up) + self.radius_dir() * self.spec.radius));
            }
            // A dot at the middle of each side, where the bricks end. No
            // radius dot: it would move all six sides at once, which
            // Ctrl + scroll does, and seven dots round a small cube leave
            // little of it to see.
            // (furniture fills a cube's box and is resized by the same dots)
            Menu::Cube | Menu::Furniture => {
                let snapped = self.spec.snapped();
                let sides = brickloft_core::spec::cube_sides(&snapped, snapped.points[0]);
                for side in 0..6 {
                    // the middle of the box as built, which is half a cell off its point when it could not be centred there
                    let mut at = DVec3::from_array(sides.map(|(low, high)| (low + high) / 2.0));
                    at[side / 2] = if side % 2 == 0 { sides[side / 2].0 } else { sides[side / 2].1 };
                    all.push((Handle::Side(side), at));
                }
            }
            // a tree: one dot at its top for its height, and one at its
            // side, half way up, for its spread; a lawn's for its blades and its reach
            Menu::Plant | Menu::Landscape => {
                // (of a hedge, at the middle of its line, the spread dot out to one side of it: along the line it was inside the hedge)
                let (foot, across) = self.tree_middle();
                all.push((Handle::Rise, foot + DVec3::Z * self.tree_height()));
                let half = DVec3::Z * (self.tree_height() / 2.0).round();
                if self.form == Menu::Plant && self.potted_box() {
                    // A plant in a pot fills a box, as furniture does: a dot
                    // on its side along x for its width and one on its side
                    // along y for its depth, each moving its own (the user,
                    // 2026-11-19, of the hanging basket, whose one dot grew
                    // both at once). The box stays centred on its point.
                    all.push((Handle::Side(1), foot + DVec3::X * self.spec.radius * self.spec.stretch.x + half));
                    all.push((Handle::Side(3), foot + DVec3::Y * self.spec.radius + half));
                } else if self.form == Menu::Plant {
                    all.push((Handle::Radius, foot + across * self.spec.radius + half));
                }
            }
            // a maze: one dot over its middle at the top of its walls, for
            // their height, and one on its rim, half way up, for its size
            Menu::Maze => {
                let foot = DVec3::new(p[0].x, p[0].y, p[0].z.floor());
                let (height, floor) = self.maze_height();
                all.push((Handle::Rise, foot + DVec3::Z * (floor + height)));
                all.push((Handle::Radius, foot + DVec3::X * self.spec.radius + DVec3::Z * (floor + (height / 2.0).round())));
            }
        }
        // where they are in the workspace, which is where they are drawn and dragged
        all.iter_mut().for_each(|h| h.1 += standing);
        all
    }

    /// Where the arrows that move the form being edited are drawn: the
    /// middle of its bricks, and how long each arrow is. They are short, and
    /// drawn over the bricks, so that a large form is not buried in them.
    ///
    /// Dragging a form by its bricks moves it in the plane facing the eye,
    /// which is two directions at once and neither of them chosen: setting
    /// one form against another that way meant turning the view between
    /// every move. An arrow moves it along one axis and no other, whatever
    /// the view.
    ///
    /// They stand at the middle of the forms they move: the one being
    /// edited and any on its grid picked with it (see `slide_grid`).
    pub fn gizmo(&self) -> Option<(DVec3, [f64; 3])> {
        // (with bricks picked in a Bricks form, at them, to move them alone: see `slide_bricks`)
        if let Some(theirs) = self.picked_gizmo() {
            return Some(theirs);
        }
        let (lo, hi) = self.grid_box()?;
        // A quarter of the way out to the furthest side of what is on the
        // grid: it grows and shrinks with the grid, and leaves most of it
        // clear. (Six tenths of the way, as it was first made, covered the
        // forms it was there to move.)
        let reach = (GIZMO * (hi - lo).max_element() / 2.0).max(1.5);
        let (lo, hi) = self.box_of(true)?;
        Some((out_of_grid(&self.spec, (lo + hi) / 2.0), [reach; 3]))
    }

    /// The box, in the grid's own cells, of every form on the grid of the
    /// one being edited. The arrows and rings stand at its middle, and so
    /// move there as the forms on the grid are moved and reshaped.
    fn grid_box(&self) -> Option<(DVec3, DVec3)> {
        self.box_of(false)
    }

    /// [`State::grid_box`], or with `picked` the box of only the form being
    /// edited and those on its grid picked with it.
    fn box_of(&self, picked: bool) -> Option<(DVec3, DVec3)> {
        let corner = |c: [i32; 3], place: [i32; 3]| DVec3::new(c[0] as f64 + place[0] as f64 / 2.0, c[1] as f64 + place[1] as f64 / 2.0, c[2] as f64 + place[2] as f64 / 2.0);
        let mine = self.bounds.map(|b| (b, self.place));
        let theirs = self.others.iter().filter(|o| o.spec.on_grid == self.spec.on_grid && (o.picked || !picked)).filter_map(|o| o.bounds.map(|b| (b, o.place)));
        mine.into_iter().chain(theirs).map(|((lo, hi), place)| (corner(lo, place), corner(hi, place))).reduce(|a, b| (a.0.min(b.0), a.1.max(b.1)))
    }

    /// Set the angle and place of the grid being edited, for every form on it.
    fn set_grid(&mut self, grid: [f64; 4], at: [f64; 3]) {
        let on = self.spec.on_grid;
        (self.spec.grid, self.spec.grid_at) = (grid, at);
        for other in self.others.iter_mut().filter(|o| o.spec.on_grid == on) {
            (other.spec.grid, other.spec.grid_at) = (grid, at);
        }
        self.scene += 1;
    }

    /// Take hold of the form being edited at a place in the view, to move
    /// it within its grid.
    pub fn take_hold(&mut self, at: DVec3) {
        self.grab = Some(into_grid(&self.spec, at));
    }

    /// Move what is picked along arrow `axis` to where the cursor's ray
    /// now passes it: the form being edited, and any on its grid picked
    /// with it (Shift + click).
    ///
    /// The arrows moved the whole grid, always. A form could then be set
    /// along one axis only by dragging it by its bricks with that axis
    /// locked, and several forms could not be moved together at all
    /// without every other form on their grid coming too. The rings still
    /// turn the whole grid: forms on one grid share its angle, so there is
    /// nothing else for a ring to turn.
    ///
    /// With every form on the grid picked (or one form alone on it) the
    /// grid itself moves, as it did: a level grid is the world's, and what
    /// is on it moves a unit at a time; a grid at an angle moves freely.
    /// Fewer than all move within the grid, a unit at a time along the
    /// grid's own axis of that name, and stop short of the forms left
    /// behind unless Ctrl is held to join them. (On a grid at an angle
    /// that axis is not quite the way the arrow points, the arrows being
    /// drawn along the world's.)
    fn slide_grid(&mut self, axis: usize, origin: DVec3, dir: DVec3) {
        let (Some(held), Some(now)) = (self.grab, self.on_arrow(axis, origin, dir)) else { return };
        let gone = now[axis] - held[axis];
        let on = self.spec.on_grid;
        if self.others.iter().any(|o| o.spec.on_grid == on && !o.picked) {
            let mut units = (gone * 2.0).round() as i32;
            let goes = |o: &Item| o.spec.on_grid == on && o.picked;
            // (into the forms in the way unless Ctrl stacks: then as far as none of them meets a form that stays; and never into a Bricks form, nor a Bricks form into anything)
            let stacks = self.stack || self.is_bricks();
            if stacks || self.others.iter().any(|o| !goes(o) && State::is_placed(o) && self.in_my_way(&o.spec)) {
                // as far as none of them meets a form that stays, a form joined on purpose aside
                let stays: Vec<Standing> = self.others.iter().filter(|o| !goes(o) && self.in_my_way(&o.spec) && o.spec.blend.is_none() && (stacks || State::is_placed(o))).flat_map(|o| lots(&o.built, &o.spec, o.place)).map(|(bricks, place)| Standing::new(&bricks, place)).collect();
                let moved: Vec<(std::borrow::Cow<[CellBrick]>, [i32; 3])> = std::iter::once((&self.built, &self.spec, self.place)).chain(self.others.iter().filter(|o| goes(o)).map(|o| (&o.built, &o.spec, o.place))).filter(|m| m.1.blend.is_none()).flat_map(|(built, spec, place)| lots(built, spec, place)).collect();
                let meets = |units: i32| {
                    moved.iter().any(|(bricks, place)| {
                        let mut at = *place;
                        at[axis] += units;
                        stays.iter().any(|stay| stay.meets(cells_of(bricks), at))
                    })
                };
                while units != 0 && meets(units) {
                    units -= units.signum();
                }
            }
            if units == 0 {
                return;
            }
            let limit = (self.handle_limit() * 2.0) as i32;
            let from = self.place[axis];
            self.place[axis] = (self.place[axis] + units).clamp(-limit, limit);
            for other in self.others.iter_mut().filter(|o| goes(o)) {
                other.place[axis] = (other.place[axis] + units).clamp(-limit, limit);
            }
            // (joined to what it now overlaps, a whole microbrick at a time, as in `move_by`; stacked, joined to nothing)
            if stacks {
                self.spec.blend = None;
            } else {
                let mut lean = [0; 3];
                lean[axis] = -units;
                self.join_where_touching(lean, true);
            }
            self.scene += 1;
            let mut held = held;
            held[axis] += (self.place[axis] - from) as f64 / 2.0;
            self.grab = Some(held);
            return;
        }
        if on_own_grid(&self.spec) {
            let mut at = self.spec.grid_at;
            at[axis] += gone;
            self.set_grid(self.spec.grid, at);
            self.grab = Some(now);
            return;
        }
        let units = (gone * 2.0).round() as i32;
        if units == 0 {
            return;
        }
        let limit = (self.handle_limit() * 2.0) as i32;
        let on = self.spec.on_grid;
        self.place[axis] = (self.place[axis] + units).clamp(-limit, limit);
        for other in self.others.iter_mut().filter(|o| o.spec.on_grid == on) {
            other.place[axis] = (other.place[axis] + units).clamp(-limit, limit);
        }
        self.scene += 1;
        let mut held = held;
        held[axis] += units as f64 / 2.0;
        self.grab = Some(held);
    }

    /// A cube as the menu starts one, to be added to the workspace: every
    /// new form begins as this, in the plain colour, and is made into
    /// whatever is wanted from there.
    ///
    /// Adding a form used to add another of the one being edited. That
    /// was a copy when a copy was wanted and something to undo when it was
    /// not: a second rug, with its pattern and colours, where a wall was
    /// meant. A copy has a button and a key of its own now (see
    /// [`State::add_copy`]). How the form being edited is fitted (its
    /// longest brick, its brick size) is carried over, being a choice
    /// about the build more than about one form.
    fn fresh_cube(&self) -> Spec {
        let fresh = Spec::default();
        let radius = fresh.radius.floor() + 0.5; // as `preset_settings` starts one
        let (points, _) = usual_points(Menu::Cube, radius);
        let s = &self.spec;
        Spec { form: Form::Cube, points, radius, fill: true, max_ext: s.max_ext, grain: s.grain, budget: s.budget, simplify: s.simplify, wedges: s.wedges, ..fresh }
    }

    /// The number of a grid no form is on yet.
    fn next_grid(&self) -> u32 {
        std::iter::once(self.spec.on_grid).chain(self.others.iter().map(|o| o.spec.on_grid)).max().unwrap_or(0) + 1
    }

    /// Start another grid with a new cube on it (see [`State::fresh_cube`]),
    /// level until its rings are turned.
    pub fn add_grid(&mut self) {
        let next = self.next_grid();
        self.add_form(Spec { on_grid: next, ..self.fresh_cube() });
        self.lock = Lock::Free;
    }

    /// Whether the form being edited shares its grid with a form that is
    /// not picked with it, and so may be moved onto a grid of its own (see
    /// [`State::own_grid`]).
    pub fn shares_grid(&self) -> bool {
        self.others.iter().any(|o| o.spec.on_grid == self.spec.on_grid && !o.picked)
    }

    /// Move the form being edited, and any picked with it on its grid, onto
    /// a grid of their own (the user, 2026-11-20: "a way, compatible with
    /// the existing undo/redo logic, to move an existing 'form' onto its
    /// own brick grid"). The new grid is the old one's copy, at the same
    /// angle and place, so nothing moves on screen; from then on the rings
    /// turn these forms alone and leave the ones they shared it with as they
    /// were. Returns whether anything moved: nothing does for a form alone
    /// on its grid, or with every form on it picked.
    ///
    /// Only the grid's number changes, which is part of every form's spec,
    /// and an undo step is a snapshot of the specs (see [`State::record`]):
    /// so it is one step to take back, with nothing kept beside it to fall
    /// out of step. The bricks are not built again either: a form's bricks
    /// do not depend on its grid (see [`as_fitted`]). Copying the old grid
    /// and not starting a level one keeps a form on a turned grid where it
    /// stands, where a level grid would have dropped it back flat.
    ///
    /// A grid kept level is the world's one grid in the game and in joins
    /// (see `join_grid` and `brz::prefab`): the forms moved go on being
    /// written with the world's bricks until their grid is turned.
    pub fn own_grid(&mut self) -> bool {
        if !self.shares_grid() {
            return false;
        }
        let (on, next) = (self.spec.on_grid, self.next_grid());
        self.spec.on_grid = next;
        for other in self.others.iter_mut().filter(|o| o.spec.on_grid == on && o.picked) {
            other.spec.on_grid = next;
        }
        self.scene += 1;
        true
    }

    /// Add a new cube (see [`State::fresh_cube`]) to the grid of the form
    /// being edited, set down beside what is there.
    pub fn add_cube(&mut self) {
        self.add_form(Spec { on_grid: self.spec.on_grid, grid: self.spec.grid, grid_at: self.spec.grid_at, ..self.fresh_cube() });
        self.lock = Lock::Free;
    }

    /// Add a copy of the form being edited to its grid: the same form,
    /// coloured the same, set down beside it. (A form added from the saved
    /// ones starts in the plain colour: a saved form has none of its own.)
    pub fn add_copy(&mut self) {
        let paint = self.paint.clone();
        self.add_form(self.full_spec());
        self.paint = paint;
    }

    /// Whether another form can be in the way of the one being edited:
    /// one on its own grid, or, the world's grid being one grid however
    /// many level groups share it, any level form when this one is level.
    fn in_my_way(&self, other: &Spec) -> bool {
        other.on_grid == self.spec.on_grid || (!on_own_grid(other) && !on_own_grid(&self.spec))
    }

    /// Where along arrow `axis` the ray from the eye through the cursor
    /// comes nearest it, as a point; `None` if the ray runs along the arrow
    /// or meets it implausibly far off.
    fn on_arrow(&self, axis: usize, origin: DVec3, dir: DVec3) -> Option<DVec3> {
        let (middle, _) = self.gizmo()?;
        let a = DVec3::AXES[axis];
        along_line(middle, a, origin, dir).map(|t| middle + a * t)
    }

    /// Take hold of arrow `axis` where the cursor's ray passes it. Returns
    /// whether it could be.
    pub fn hold_arrow(&mut self, axis: usize, origin: DVec3, dir: DVec3) -> bool {
        self.grab = self.on_arrow(axis, origin, dir);
        self.grab.is_some()
    }

    /// Move the form being edited by so many units; `held` is the point of
    /// it the drag has hold of. Into the forms in the way, and joined to
    /// them; or with Ctrl, onto them or beside them and not joined.
    fn move_by(&mut self, by: [i32; 3], held: DVec3) {
        let stacks = self.stack || self.is_bricks();
        let Some(by) = (if stacks { self.clear_of_others(by) } else { self.clear_of(by, State::is_placed) }) else { return };
        if by == [0; 3] {
            return;
        }
        let limit = (self.handle_limit() * 2.0) as i32;
        let from = self.place;
        self.place = [0, 1, 2].map(|k| (self.place[k] + by[k]).clamp(-limit, limit));
        // (a landscape of studded plates moves a stud across and a plate up
        // at a time, to the nearest, so that its plates stay on the world's
        // stud grid: see `on_studs`)
        self.place = self.on_studs(self.place);
        // Stacked, it is clear of them and joined to none. Otherwise joined
        // to what it now overlaps; and a joined form goes a whole
        // microbrick at a time, to stay on the cells of the form it joins:
        // an odd unit short of the pointer here, and the rest when the
        // pointer has gone another unit.
        if stacks {
            self.spec.blend = None;
        } else {
            self.join_where_touching(by.map(|v| -v), true);
        }
        let by = [0, 1, 2].map(|k| self.place[k] - from[k]);
        self.scene += 1;
        // what is held moves with the form
        self.grab = Some(held + DVec3::new(by[0] as f64, by[1] as f64, by[2] as f64) / 2.0);
    }

    /// Move `handle` to where the ray from the eye through the cursor meets
    /// its drag plane.
    pub fn drag(&mut self, handle: Handle, origin: DVec3, dir: DVec3, view: DVec3) {
        let place = |state: &State| match handle {
            Handle::Point(i) => state.spec.points.get(i).map(|p| *p + state.grown_out(i)),
            Handle::Pull(i) => state.spec.pulls.get(i).map(|(at, by)| *at + DVec3::Z * by.z),
            _ => None,
        };
        if let Handle::Spin(axis) = handle {
            // Round its ring, by whole degrees: the grid as it was when the
            // ring was taken hold of, turned by as far as the cursor has
            // gone round since, about the world's axis, as the ring is
            // drawn. What was at the rings' middle stays there.
            let Some((from, was, about_world, middle)) = self.spin_from else { return };
            let Some(now) = self.round_ring(axis, about_world, origin, dir) else { return };
            let by = (now - from).to_degrees().round().to_radians();
            let mut grid = turns(was, about(axis, by));
            // a hair off level after a full turn back is level
            if grid[3].abs() > 1.0 - 1e-9 {
                grid = LEVEL;
            }
            if grid == LEVEL {
                self.set_grid(self.spec.grid, self.spec.grid_at);
                self.level();
            } else {
                let at = about_world - turned_way(grid, middle, false);
                self.set_grid(grid, at.to_array());
            }
            return;
        }
        if let Handle::Slide(axis) = handle {
            // (the bricks picked, if there are any; otherwise the grid and all on it)
            if self.selection().is_empty() {
                self.slide_grid(axis, origin, dir);
            } else {
                self.slide_bricks(axis, origin, dir);
            }
            return;
        }
        // Everything else is done within the form's grid: the cursor's ray
        // is taken into the grid first, and then moves the form, or a dot
        // of it, as it would on a level one.
        let up = self.camera_up;
        let (origin, dir, view, up) = if !on_own_grid(&self.spec) {
            (origin, dir, view, up)
        } else {
            (into_grid(&self.spec, origin), turned_way(self.spec.grid, dir, true), turned_way(self.spec.grid, view, true), turned_way(self.spec.grid, up, true))
        };
        let before = place(self);
        // A form that has been turned is dragged as it was before the turn:
        // the cursor's ray is turned back, and then moves the dots of the
        // form as fitted. Not a move of the whole form, which is the same
        // whichever way it faces.
        let turn = brickloft_core::spec::Turn::of(&self.spec.snapped());
        let (origin, dir, view, up) = if turn.is_none() || matches!(handle, Handle::Move | Handle::Bricks | Handle::Face(_)) {
            (origin, dir, view, up)
        } else {
            let standing = self.standing();
            (turn.back(origin - standing) + standing, turn.back_way(dir), turn.back_way(view), turn.back_way(up))
        };
        self.drag_alone(handle, origin, dir, view, up);
        // The dots near the one dragged go with it, by less the further off
        // they are, and by `follow` of its own movement at most: a run of
        // points is then moved as a shape, not one point at a time out of a
        // line the others still hold. A lawn's touches, the only added
        // points, neither follow nor are followed: each is a touch of the
        // brush of its own.
        let (Some(before), Some(after)) = (before, place(self)) else { return };
        let moved = after - before;
        if self.follow <= 0.0 || moved == DVec3::ZERO {
            return;
        }
        // (Once three times the form's own reach of added points. A plant
        // was held to what that reach starts at, so that a hedge's ends did
        // not come along when its middle dot was dragged; with added points
        // gone from all but grass, every form is.)
        let reach = FOLLOW_REACH;
        let share = |at: DVec3| {
            let d = at.distance(before);
            if d < reach { self.follow * 0.5 * (1.0 + (std::f64::consts::PI * d / reach).cos()) } else { 0.0 }
        };
        let on_grid = |v: f64| if self.fine_snap { snap(v) } else { v.floor() + 0.5 };
        self.spec.points = self.spec.points.iter().enumerate().map(|(j, p)| if handle == Handle::Point(j) || matches!(handle, Handle::Pull(_)) { *p } else { (*p + moved * share(*p)).map(on_grid) }).collect();
    }

    /// [`State::drag`], for the one dot alone.
    fn drag_alone(&mut self, handle: Handle, origin: DVec3, dir: DVec3, view: DVec3, up: DVec3) {
        // (a side of a placed brick, along its axis, as a cube's side is)
        if let Handle::Face(side) = handle {
            self.resize_brick(side, origin, dir);
            return;
        }
        // A touch on grass's ground is dragged straight up and down, which
        // changes how far it raises or lowers the ground, or the height it
        // flattens to. Where it is and how far it reaches stay as they are.
        if let (Handle::Pull(i), true) = (handle, self.is_grass()) {
            let Some(&(from, by)) = self.spec.pulls.get(i) else { return };
            // With Ctrl held it is a stroke: the brush is dragged over
            // the ground, and wherever the cursor has gone 0.4 of the
            // brush's range from the last touch, the same touch is made
            // again there. A flattening stroke keeps the level it began
            // at, as such a tool does. The cursor's place is taken on
            // the level the last touch left its own middle at.
            if self.lift {
                let Some(&(last, same)) = self.spec.pulls.last() else { return };
                let level = last.z.floor() + brickloft_core::spec::grass_ground(&self.spec.snapped(), last) + self.standing().z;
                if dir.z.abs() < 1e-6 || self.spec.pulls.len() >= brickloft_core::spec::MOST_TOUCHES {
                    return;
                }
                let along = (level - origin.z) / dir.z;
                let hit = origin + dir * along - self.standing();
                let here = DVec3::new(hit.x.round().clamp(-self.handle_limit(), self.handle_limit()), hit.y.round().clamp(-self.handle_limit(), self.handle_limit()), last.z);
                let apart = same.x.max(brickloft_core::tree::LEAST_RANGE) * 0.4;
                if along > 0.0 && along < 2000.0 && here.truncate().distance(last.truncate()) >= apart {
                    self.spec.pulls.push((here, same));
                }
                return;
            }
            // Where the drag is measured from, kept from its start: a touch
            // of Elevation just made, where the grass was clicked, at 0 (and
            // not its dot, which stands at its foot: taken from the dot, the
            // first movement of the mouse would have raised the ground by
            // the height of the grass clicked on, before the hand had gone
            // either way); a dot taken hold of, where it is, at its height.
            let anchor = match self.touch_anchor.filter(|(held, ..)| *held == i) {
                Some((_, at, amount)) => (at, amount),
                None => {
                    let grip = self.held_touch.filter(|(held, _)| *held == i).map(|(_, above)| (from + self.standing() + DVec3::Z * above, 0.0));
                    let held = grip.unwrap_or((from + self.standing() + DVec3::Z * by.z, by.z));
                    self.touch_anchor = Some((i, held.0, held.1));
                    held
                }
            };
            let Some(raised) = raised_by(anchor.0, origin, dir, view, up) else { return };
            let floor = from.z.floor() - from.z;
            let amount = snap(anchor.1 + raised).clamp(-self.handle_limit(), self.handle_limit());
            self.spec.pulls[i].1.z = if Brush::flattens(by) { amount.max(floor.min(0.0)).max(0.0) } else { amount };
            return;
        }
        let held = if matches!(handle, Handle::Move | Handle::Bricks) { self.grab } else { self.dots().iter().find(|(h, _)| *h == handle).map(|h| h.1) };
        let Some(at) = held else { return };
        // A side of a cube moves along the one axis it faces, to wherever
        // on that axis the cursor's ray comes nearest, as an arrow does. In
        // the plane facing the eye, as the radius dot is dragged, a side
        // that faces away from the eye hardly moved at all: the cursor
        // going up the screen is then mostly a movement upwards.
        //
        // The side opposite stays where it is, so the middle moves by half
        // as much. A circle's middle stays put when its rim is pulled, and
        // a cube could have done the same; but a box is laid against
        // things, a floor up to a wall, and with both sides moving at once
        // the one already in place would have to be put back after every
        // change to the other.
        // A side of a plant's pot: its width along x or its depth along y,
        // the other kept, the box centred on its point (see `dots`).
        if let (Handle::Side(side), Menu::Plant) = (handle, self.form) {
            let axis = (side / 2).min(1);
            let Some(gone) = along_line(at, DVec3::AXES[axis], origin, dir) else { return };
            // (the dot is on the high side, its half width out from the middle: a whole microbrick of width at a time)
            let wide = self.spec.radius * self.spec.stretch.x;
            let half = (((if axis == 0 { wide } else { self.spec.radius }) + gone) * 2.0).round().clamp(2.0, self.handle_limit()) / 2.0;
            if axis == 0 {
                self.spec.stretch.x = half / self.spec.radius;
            } else {
                self.spec.radius = half;
                self.spec.stretch.x = wide / half;
            }
            return;
        }
        if let Handle::Side(side) = handle {
            let snapped = self.spec.snapped();
            let Some(&middle) = snapped.points.first() else { return };
            let (axis, (low, high)) = (side / 2, brickloft_core::spec::cube_sides(&snapped, middle)[(side / 2).min(2)]);
            let Some(gone) = along_line(at, DVec3::AXES[axis], origin, dir) else { return };
            // on a whole microbrick, never past the side opposite, and no further out than any dot goes
            let (low, high) = if side % 2 == 0 { ((low + gone).round().clamp(-self.handle_limit(), high - 1.0), high) } else { (low, (high + gone).round().clamp(low + 1.0, self.handle_limit())) };
            // The same sides as a middle, half a side and a stretch, which
            // is how the form is kept (see `Form::Cube`): the radius and
            // the other four sides exactly as the build has them now.
            self.spec.radius = snapped.radius;
            self.spec.points[0] = middle;
            self.spec.points[0][axis] = (low + high) / 2.0;
            self.spec.stretch[axis] = (high - low) / 2.0 / snapped.radius;
            // A cube given quarter turns is turned about its middle, which
            // has just moved: left at that, the whole cube shifted as a
            // side was dragged, and the side opposite did not stay put.
            // So the cube is moved back by as far as a point of that side
            // has gone. (Whole cells: a turn is about a lattice point.)
            let (was, now) = (brickloft_core::spec::Turn::of(&snapped), brickloft_core::spec::Turn::of(&self.spec.snapped()));
            let mut kept = middle;
            kept[axis] = if side % 2 == 0 { high } else { low };
            let back = ((was.point(kept) - now.point(kept)) * 2.0).round();
            if back != DVec3::ZERO {
                self.place = [0, 1, 2].map(|k| self.place[k] + back[k] as i32);
                self.scene += 1;
            }
            return;
        }
        let normal = match (handle, self.lock) {
            // (placed bricks with Ctrl held: on the level through the point held, so that they keep their height: see `move_bricks`)
            (Handle::Bricks, _) if self.stack => DVec3::Z,
            (Handle::Point(_) | Handle::Move | Handle::Bricks, Lock::Axis(a)) => DVec3::AXES[a],
            _ => view,
        };
        // A plane seen nearly edge on is no good to drag in: the cursor's
        // ray runs almost along it, and a pixel of mouse travel is many
        // cells along the plane, so a dot kept to X = somewhere and seen
        // from the side shot off into the distance. Seen flatter than about
        // 17 degrees, the dot is dragged in the plane facing the eye
        // instead, which moves it as far as the cursor moves, and the kept
        // axis is put back afterwards (below), so it still does not leave
        // its plane.
        let normal = if view.dot(normal).abs() < EDGE_ON { view } else { normal };
        let facing = dir.dot(normal);
        if facing.abs() < 1e-6 {
            return; // looking along the plane: the cursor does not pick a point on it
        }
        let along = (at - origin).dot(normal) / facing;
        // Towards the horizon the cursor's ray runs almost along the drag
        // plane and meets it very far away (or, above the horizon, behind
        // the camera): one more pixel of mouse travel would fling the handle
        // thousands of cells. A handle may move at most a few times its own
        // distance from the eye in one go; beyond that the drag is ignored
        // and the handle stays where it was until the cursor comes back.
        let reach = at.distance(origin);
        if !(along > 0.0 && along <= 4.0 * reach.max(15.0)) {
            return;
        }
        let hit = origin + dir * along;
        // and never further from the origin than this, however it got there
        let limit = self.handle_limit();
        let hit = hit.clamp(DVec3::splat(-limit), DVec3::splat(limit));
        let step = |v: f64| if self.fine_snap { snap(v) } else { v.floor() + 0.5 };
        // the form's own points are where they would be if it stood at the origin
        let standing = self.standing();
        let (hit, at) = if matches!(handle, Handle::Move | Handle::Bricks) { (hit, at) } else { (hit - standing, at - standing) };
        match handle {
            Handle::Point(i) => {
                // (a landscape's dot is shown at its grown edge, and the point it stands for is that far in)
                let out = self.grown_out(i);
                let hit = hit - out;
                let mut to = DVec3::new(step(hit.x), step(hit.y), step(hit.z));
                if let Lock::Axis(a) = self.lock {
                    to[a] = self.spec.points[i][a]; // exactly, whatever rounding did
                }
                self.spec.points[i] = to;
            }
            Handle::Move => {
                // The whole form, a unit at a time: half a cell. Only where
                // it stands changes, so it is the same bricks wherever it is.
                let mut by = [0, 1, 2].map(|k| ((hit[k] - at[k]) * 2.0).round() as i32);
                if let Lock::Axis(a) = self.lock {
                    by[a] = 0;
                }
                self.move_by(by, at);
            }
            // the bricks picked, a whole cell at a time
            Handle::Bricks => self.move_bricks(at, hit),
            Handle::Slide(_) | Handle::Spin(_) | Handle::Side(_) | Handle::Face(_) => unreachable!("answered above"),
            // (a lawn's touch is answered above too; no other form has added points to drag)
            Handle::Pull(_) => {}
            Handle::Radius => match self.form {
                Menu::Plant | Menu::Landscape => {
                    let (foot, across) = self.tree_middle();
                    let least = if self.form == Menu::Plant { brickloft_core::tree::Tree::least_spread(self.spec.tree.kind) } else { brickloft_core::tree::LEAST_SPREAD };
                    self.spec.radius = snap((hit - foot).dot(across).abs()).clamp(least, self.handle_limit());
                }
                Menu::Imported => {
                    // (from its foot: the dot is one radius out if its longest side lies level, and two up if that side is its height)
                    let (foot, along) = (self.spec.points[0], self.radius_dir());
                    let out = (hit - DVec3::new(foot.x, foot.y, foot.z.floor())).dot(along) / (1.0 + along.z);
                    self.spec.radius = snap(out.abs()).clamp(1.0, self.handle_limit());
                }
                // (the forms with a radius dot of their own; the others have none, and this is never asked of them)
                Menu::Circle | Menu::Sphere | Menu::Pyramid | Menu::Maze | Menu::Pillar | Menu::Arch | Menu::Spline | Menu::Revolve | Menu::Cube | Menu::Furniture | Menu::Bricks => {
                    let out = (hit - self.spec.points[0]).dot(self.radius_dir());
                    self.spec.radius = snap(out.abs()).clamp(0.5, self.handle_limit());
                }
            },
            Handle::Rise => match self.form {
                Menu::Maze => {
                    let height = (hit.z - self.spec.points[0].z.floor() - self.maze_height().1).round();
                    self.spec.rise = Some(height.clamp(1.0, self.handle_limit()));
                }
                Menu::Plant => {
                    let height = snap(hit.z - self.spec.points[0].z.floor()).round();
                    self.spec.rise = Some(height.clamp(brickloft_core::tree::Tree::least_height(self.spec.tree.kind), self.handle_limit()));
                }
                Menu::Landscape => {
                    let height = snap(hit.z - self.spec.points[0].z.floor()).round();
                    self.spec.rise = Some(height.clamp(brickloft_core::grass::LEAST_HEIGHT, self.handle_limit()));
                }
                // (the column's height, over its pedestal)
                Menu::Pillar => {
                    let height = (hit.z - self.spec.points[0].z.floor() - self.pillar_height().0).round();
                    self.spec.rise = Some(height.clamp(3.0, self.handle_limit()));
                }
                // (an arch on its two feet; no other form has a rise dot)
                Menu::Arch | Menu::Circle | Menu::Spline | Menu::Sphere | Menu::Revolve | Menu::Pyramid | Menu::Cube | Menu::Furniture | Menu::Imported | Menu::Bricks => {
                    let mid = (self.spec.points[0] + self.spec.points[1]) / 2.0;
                    self.spec.rise = Some(snap(hit.z - mid.z).clamp(0.5, self.handle_limit()));
                }
            },
        }
    }

    /// Whether Alt + click adds a point to the form: on grass, a touch of
    /// the brush on its ground. No other form takes one.
    ///
    /// Every curve, a sphere, a pyramid, a cube, a revolve, a hedge and
    /// reeds once took points added with Alt + click and dragged to pull
    /// the form out of shape. That was removed at the user's word, because
    /// it gave bad results on the sphere and every other form; the lawn's
    /// terrain is the one place it shapes well, as touches of a brush.
    pub fn can_pull(&self) -> bool {
        self.is_grass()
    }

    /// Touch grass's ground with the brush where `at`, a place in the view
    /// (where a brick was clicked), is over it, to be dragged from there.
    /// Returns its handle, or `None` if the form is not grass (see
    /// [`State::can_pull`]) or has as many touches as it may.
    pub fn add_pull(&mut self, at: DVec3) -> Option<Handle> {
        if !self.can_pull() || self.spec.pulls.len() >= brickloft_core::spec::MOST_TOUCHES {
            return None;
        }
        // (where it was clicked, as it is in the form's own grid: on the ground, under the click)
        let at = into_grid(&self.spec, at) - self.standing();
        let on = DVec3::new(at.x.round(), at.y.round(), self.spec.points.first().map_or(0.0, |p| p.z));
        // (kept as it is in the form before any turn, as all the form's points are, and the click with it)
        let turn = brickloft_core::spec::Turn::of(&self.spec.snapped());
        let (on, clicked) = (turn.back(on), turn.back(at));
        // A touch of the brush as the panel has it. Flattening is to the
        // height the ground has where it was touched, as it is in the
        // games that have such a tool: touch a hilltop to make a terrace
        // at its height, or the flat beside a hill to level the hill's foot.
        let level = if self.brush.action == Action::Flatten { snap(brickloft_core::spec::grass_ground(&self.spec.snapped(), on)) } else { 0.0 };
        self.spec.pulls.push((on, self.brush.touch(level)));
        // Elevation's touch starts at 0 and is dragged from where the
        // grass was clicked, up to raise the ground or down to lower it.
        // (A flattening touch is dragged by its dot, as it always was: it
        // starts on the ground, where its dot is.)
        self.held_touch = (self.brush.action == Action::Elevation).then_some((self.spec.pulls.len() - 1, clicked.z - on.z));
        self.touch_anchor = None;
        // The brush stays the brush: the panel's sliders set what the next
        // touch will be, and change no touch already made. A touch just
        // made, or one dragged, used to become the one the sliders changed,
        // so widening the range for the next stroke widened the last one,
        // which is not what a brush does. A touch is changed by the panel
        // only when asked (see `panel::brush`).
        self.touched = None;
        Some(Handle::Pull(self.spec.pulls.len() - 1))
    }

    /// How far from a landscape's point `i` its dot is shown: on its edge
    /// as last built, along the way out of the outline at that point.
    /// Nothing for any other form.
    ///
    /// The user, 2026-11-19: the dots should follow the landscape's extent,
    /// "what you see and drag is the landscape's real edge". The edge moves
    /// off the points two ways: out, by the slope that lowering the ground
    /// grows round the landscape (see `brickloft_core::grass::banked`), and
    /// in or out, where Curviness rounds a corner or wobbles the edge. The
    /// points themselves stay where the outline is, and the dots are drawn
    /// and dragged at the edge; the other way, keeping the points at the
    /// grown edge, would move the outline in as the landscape grew, and
    /// the bank with it, so that the ground the user sculpted inside it
    /// jumped whenever a touch dug deeper (the bank goes through the lawn's
    /// level at the outline however far it grows).
    pub fn grown_out(&self, i: usize) -> DVec3 {
        if self.form != Menu::Landscape {
            return DVec3::ZERO;
        }
        // (the lawn as last built: see `State::reach`)
        self.reach.as_ref().and_then(|(_, _, out)| out.get(i).copied()).unwrap_or(DVec3::ZERO)
    }

    /// A landscape's edge as last built, for MCP: how far it grew past its
    /// points, and where each point's dot is (see [`State::grown_out`]).
    pub fn landscape_edge(&self) -> Option<(f64, Vec<DVec3>)> {
        let (grown, _, _) = self.reach.as_ref().filter(|_| self.form == Menu::Landscape)?;
        Some((*grown, (0..self.spec.points.len()).map(|i| self.spec.points[i] + self.grown_out(i)).collect()))
    }

    /// Whether the form being edited is a lawn.
    pub fn is_grass(&self) -> bool {
        self.form == Menu::Landscape
    }

    /// Take off one touch of a lawn's brush, by its number: Alt + right
    /// click on its dot. (No other form has added points to take off.)
    pub fn remove_pull_at(&mut self, which: usize) {
        if which < self.spec.pulls.len() {
            self.spec.pulls.remove(which);
            // (a held touch's number would now name another)
            self.held_touch = None;
        }
    }
}

/// A form's bricks where they stand: its place in units, the box that
/// holds them all, and the cells of their boxes.
///
/// The cells are listed only when something is asked about that comes
/// inside the box. Listing them is the costly part (a sphere of radius 40
/// has a quarter of a million), and it was done for every form on the grid
/// each time the form being edited was rebuilt or moved, whether or not
/// anything was near: a cube being resized beside a large sphere listed
/// the sphere's cells many times a second, to find each time that the two
/// were apart.
struct Standing {
    bricks: Vec<CellBrick>,
    cells: std::cell::OnceCell<std::collections::HashSet<[i32; 3]>>,
    /// the box of all its bricks, in cells
    low: [i32; 3],
    high: [i32; 3],
    place: [i32; 3],
}

impl Standing {
    fn new(bricks: &[CellBrick], place: [i32; 3]) -> Standing {
        let (low, high) = bricks_box(bricks).unwrap_or(([0; 3], [0; 3]));
        Standing { bricks: bricks.to_vec(), cells: std::cell::OnceCell::new(), low, high, place }
    }

    /// Whether any of `cells`, of a form standing at `place`, overlaps this one.
    ///
    /// The two forms' cells need not line up: one may stand an odd unit off
    /// the other along any axis. A cell of the one then lies across two of
    /// the other's along that axis, so up to eight are looked at for each.
    /// Laying every cell out as eight unit cubes would line everything up
    /// and take eight times the memory to say the same thing.
    fn meets(&self, mut cells: impl Iterator<Item = [i32; 3]>, place: [i32; 3]) -> bool {
        // in this form's units; a cell is two units along each axis
        let off = [0, 1, 2].map(|k| place[k] - self.place[k]);
        cells.any(|c| {
            let low = [0, 1, 2].map(|k| 2 * c[k] + off[k]);
            // (outside the box of this form: no need to know its cells)
            if (0..3).any(|k| low[k] + 2 <= 2 * self.low[k] || low[k] >= 2 * self.high[k]) {
                return false;
            }
            let mine = self.cells.get_or_init(|| cells_of(&self.bricks).collect());
            let first = low.map(|u| u.div_euclid(2));
            let more = low.map(|u| u.rem_euclid(2));
            (0..=more[2]).any(|z| (0..=more[1]).any(|y| (0..=more[0]).any(|x| mine.contains(&[first[0] + x, first[1] + y, first[2] + z]))))
        })
    }
}

/// Where a form's cells end up if moved by `by` units from `place`: there,
/// if that is clear of the forms in `taken`, or else the nearest place
/// straight up or straight out to one side that is. `None` if there is none
/// within reach.
///
/// Up or sideways and never down, so that a form brought down onto another
/// comes to rest on top of it.
fn way_out(mine: &[(Vec<[i32; 3]>, [i32; 3])], taken: &[Standing], by: [i32; 3]) -> Option<[i32; 3]> {
    let hits = |shift: [i32; 3]| {
        mine.iter().any(|(cells, place)| {
            let at = [0, 1, 2].map(|k| place[k] + shift[k]);
            taken.iter().any(|t| t.meets(cells.iter().copied(), at))
        })
    };
    if !hits(by) {
        return Some(by);
    }
    // no further, in units, than would lift or slide it clear of everything
    let span = |k: usize| {
        let theirs = taken.iter().flat_map(|t| [2 * t.low[k] + t.place[k], 2 * (t.high[k] - 1) + t.place[k]]);
        let all = theirs.chain(mine.iter().flat_map(|(cells, place)| cells.iter().map(move |c| 2 * c[k] + place[k] + by[k])));
        let (lo, hi) = all.fold((i32::MAX, i32::MIN), |(lo, hi), v| (lo.min(v), hi.max(v)));
        hi - lo + 4
    };
    let furthest = span(0).max(span(1)).max(span(2));
    for d in 1..=furthest {
        // up first: of two ways out equally near, onto is the one meant
        for way in [[0, 0, 1], [1, 0, 0], [-1, 0, 0], [0, 1, 0], [0, -1, 0]] {
            let shift = [by[0] + way[0] * d, by[1] + way[1] * d, by[2] + way[2] * d];
            if !hits(shift) {
                return Some(shift);
            }
        }
    }
    None
}

/// A form's bricks as [`Standing`] and [`way_out`] take them: in lots,
/// each on the cells of the place it stands at, in units. A fitted form is
/// one lot, at its place. A placed brick a unit off its form's cells is
/// built on the cell below (see `brickloft_core::bricks::Brick::cell`), so
/// a Bricks form's bricks are taken in a lot for each way of standing off,
/// at its place and that unit more: every box exactly where it is, which a
/// form moved up to them stops against.
fn lots<'a>(built: &'a Built, spec: &Spec, place: [i32; 3]) -> Vec<(std::borrow::Cow<'a, [CellBrick]>, [i32; 3])> {
    if spec.form != Form::Bricks {
        return vec![(std::borrow::Cow::Borrowed(&built.bricks[..]), place)];
    }
    let mut by_odd: std::collections::BTreeMap<[i32; 3], Vec<CellBrick>> = std::collections::BTreeMap::new();
    for b in spec.bricks.iter() {
        by_odd.entry(b.odd()).or_default().push(b.cell());
    }
    by_odd.into_iter().map(|(odd, bricks)| (std::borrow::Cow::Owned(bricks), [0, 1, 2].map(|k| place[k] + odd[k]))).collect()
}

/// Every cell in the boxes of some bricks.
fn cells_of(bricks: &[CellBrick]) -> impl Iterator<Item = [i32; 3]> + '_ {
    bricks.iter().flat_map(|b| {
        let (min, ext) = (b.min, b.ext);
        (0..ext[2]).flat_map(move |z| (0..ext[1]).flat_map(move |y| (0..ext[0]).map(move |x| [min[0] + x, min[1] + y, min[2] + z])))
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use brickloft_core::shapes::Special;

    #[test]
    fn the_menu_is_in_its_order_and_every_form_of_the_core_has_its_entry() {
        // (no Bricks: a Bricks form is made by dropping a brick from the palette, which every form has)
        assert_eq!(Menu::OFFERED.map(Menu::name), ["Arch", "Circle", "Spline", "Sphere", "Revolve", "Pyramid", "Cube", "Plant", "Landscape", "Furniture", "Maze", "Pillar"]);
        // each entry's form is under that entry again, and so is each form the list leaves out
        let mut state = State::new();
        for menu in Menu::OFFERED.into_iter().chain([Menu::Imported, Menu::Bricks]) {
            assert_eq!(Menu::of(state.form_for(menu)), menu, "{}", menu.name());
        }
        // and an arch with three points or more is an arc or a curve, under Arch still
        state.spec.points = vec![cell(0.0, 0.0, 0.0), cell(4.0, 0.0, 6.0), cell(8.0, 0.0, 0.0)];
        assert_eq!((state.form_for(Menu::Arch), Menu::of(Form::Arc)), (Form::Arc, Menu::Arch));
    }

    /// A plant as Randomize sets one down, made the way `plant_form` once
    /// made it: a whole editor, its form made a plant, its kind chosen.
    fn plant_the_long_way(kind: brickloft_core::tree::Kind, height: f64, spread: f64, seed: u64, season: usize) -> (Spec, Paint) {
        let mut plant = State::new();
        plant.form = Menu::Plant;
        plant.preset();
        plant.usual_tree(kind);
        (plant.spec.tree.seed, plant.spec.rise, plant.spec.radius) = (seed, Some(height), spread);
        let (_, paint) = State::plant_form(kind, height, spread, seed, season);
        // (its colours are chosen by its season, as they are below: what is compared is everything else)
        plant.paint.colours = paint.colours.clone();
        use brickloft_core::tree::Kind;
        if matches!(kind, Kind::Oak | Kind::Beech | Kind::Willow | Kind::Kapok) {
            plant.spec.tree.fullness = 100;
        }
        if season == 4 && matches!(kind, Kind::Oak | Kind::Beech | Kind::Birch | Kind::Willow) {
            plant.spec.tree.extras = true;
        }
        (plant.full_spec(), plant.paint)
    }

    #[test]
    fn a_plant_randomize_sets_down_is_the_plant_a_whole_editor_made() {
        // (`plant_form` made a `State` for every plant: a landscape of 48 plants made 48 editors)
        for (kind, _) in brickloft_core::tree::KINDS {
            for season in 0..5 {
                for (height, spread, seed) in [(30.0, 9.0, 1), (61.0, 22.5, 77)] {
                    let made = State::plant_form(kind, height, spread, seed, season);
                    assert_eq!(made, plant_the_long_way(kind, height, spread, seed, season), "{kind:?} in season {season}");
                }
            }
        }
    }

    #[test]
    fn every_preset_builds() {
        let mut state = State::new();
        // (but a mesh, which has nothing to build until a file is opened for it: see `import::tests`)
        // (and a Bricks form, which the list leaves out and MCP's add_form still starts)
        for form in Menu::OFFERED.into_iter().chain([Menu::Bricks]) {
            state.form = form;
            state.preset();
            assert!(state.refresh(|| 0.0));
            assert_eq!(state.problem, None, "{}", form.name());
            assert!(!state.built.bricks.is_empty(), "{}", form.name());
            let (lo, hi) = state.bounds.expect("a built form has bounds");
            assert!(state.built.bricks.iter().all(|b| (0..3).all(|i| lo[i] <= b.min[i] && b.min[i] + b.ext[i] <= hi[i])));
            assert!((0..3).all(|i| state.built.bricks.iter().any(|b| b.min[i] == lo[i]) && state.built.bricks.iter().any(|b| b.min[i] + b.ext[i] == hi[i])));
            assert!(!state.refresh(|| 0.0), "nothing changed, so nothing should rebuild");
        }
    }

    /// The Conic arch and Spline's Bézier mode (the user, 2026-11-18):
    /// choosing Conic gives the arch its control over the middle, weight 1,
    /// the parabola of the arch's height; leaving it drops the control and
    /// keeps the crown's height; and a spline in its Bézier mode is the
    /// core's Bézier curve, never closed.
    #[test]
    fn choosing_a_conic_arch_or_the_bezier_mode_keeps_the_dots() {
        let mut state = State::new();
        state.form = Menu::Arch;
        state.preset();
        let feet = state.spec.points.clone();
        let conic = ARCHES.iter().position(|a| a.1 == ArchType::Conic).unwrap();
        state.set_arch(0, conic);
        assert!(state.conic() && state.spec.points.len() == 3 && state.spec.weights == [1.0; 3] && state.full_spec().form == Form::Arch(ArchType::Conic));
        assert_eq!((state.spec.points[0], state.spec.points[2]), (feet[0], feet[1]));
        assert!(state.refresh(|| 0.0) && state.problem.is_none());
        state.set_arch(conic, 0);
        assert!(state.has_rise() && state.spec.points == feet && state.full_spec().form == Form::Arch(ArchType::Round));
        // the Spline entry: through its points, or pulled towards them
        state.form = Menu::Spline;
        state.preset();
        state.spec.closed = true;
        state.pulled = true;
        let pulled = state.full_spec();
        assert!(pulled.form == Form::Bezier && !pulled.closed && Menu::of(Form::Bezier) == Menu::Spline);
        state.load_spec(Spec { form: Form::Spline, ..pulled.clone() });
        assert!(!state.pulled);
        state.load_spec(pulled);
        assert!(state.pulled && state.refresh(|| 0.0) && state.problem.is_none());
    }

    /// A spline stretched long gains dots along its long spans when the
    /// drag ends (the user, 2026-11-18): every span then no longer than
    /// `LONGEST_SPAN` and a little rounding, the curve moved by under a cell
    /// (measured both ways between the two curves), the closing span of a
    /// loop counted, the Bézier mode left alone, and never past 64 dots.
    #[test]
    fn a_spline_stretched_long_gains_dots_and_keeps_its_shape() {
        use brickloft_core::curves::catmull_rom;
        // the furthest any point of one curve is from the other
        let apart = |a: &[DVec3], b: &[DVec3]| a.iter().map(|p| b.windows(2).map(|w| { let (d, t) = (w[1] - w[0], 0.0f64); let t = ((*p - w[0]).dot(d) / d.length_squared().max(1e-12)).clamp(t, 1.0); p.distance(w[0] + d * t) }).fold(f64::MAX, f64::min)).fold(0.0, f64::max);
        let mut state = State::new();
        state.form = Menu::Spline;
        state.preset();
        assert_eq!(state.fill_spline(), 0, "the spline as it starts");
        let mut worst: f64 = 0.0;
        for (far, closed) in [(60.0, false), (150.0, false), (90.0, true)] {
            state.preset();
            state.spec.closed = closed;
            state.spec.points[3] = cell(far, 0.0, 30.0);
            let before = catmull_rom(&state.spec.points, closed).unwrap();
            let added = state.fill_spline();
            let after = catmull_rom(&state.spec.points, closed).unwrap();
            let moved = apart(&before, &after).max(apart(&after, &before));
            worst = worst.max(moved);
            assert!(added >= 2 && moved < 1.0, "stretched to {far}, closed {closed}: {added} dots added, the curve moved {moved:.2}");
            // no span now longer than the limit, but for the rounding of the dots to the lattice (the closing span too)
            let n = state.spec.points.len();
            for k in 0..if closed { n } else { n - 1 } {
                let (a, b) = (state.spec.points[k], state.spec.points[(k + 1) % n]);
                assert!(a.distance(b) <= LONGEST_SPAN + 1.5, "span {k} of {n}: {} long", a.distance(b));
            }
            assert!(state.refresh(|| 0.0) && state.problem.is_none());
        }
        eprintln!("the curve moved {worst:.3} at the most");
        // the Bézier mode is left as it is
        state.pulled = true;
        state.spec.points[3] = cell(300.0, 0.0, 0.0);
        let points = state.spec.points.clone();
        assert!(state.fill_spline() == 0 && state.spec.points == points);
        // never past 64 dots
        state.pulled = false;
        state.spec.points = (0..60).map(|k| cell(k as f64 * 6.0, 0.0, if k % 2 == 0 { 0.0 } else { 6.0 })).collect();
        state.spec.points[59] = cell(390.0, 0.0, 200.0);
        state.fill_spline();
        assert_eq!(state.spec.points.len(), brickloft_core::spec::MOST_POINTS);
    }

    #[test]
    fn an_arc_through_three_points_opens_as_an_arch_with_three() {
        // (as a save or MCP gives one: the panel has no way to add a point the form is drawn through)
        let mut state = State::new();
        state.form = Menu::Arch;
        state.preset();
        let feet = state.spec.points.clone();
        assert!(state.has_rise() && matches!(state.full_spec().form, Form::Arch(_)));
        let mut arc = state.full_spec();
        arc.form = Form::Arc;
        arc.points.insert(1, cell(0.0, 0.0, 6.0));
        state.load_spec(arc);
        assert_eq!((state.form, state.spec.points.len(), state.spec.points[0], state.spec.points[2]), (Menu::Arch, 3, feet[0], feet[1]));
        assert!(!state.has_rise() && state.full_spec().form == Form::Arc);
        assert!(state.refresh(|| 0.0) && state.problem.is_none());
        // and with more, the curve through them all
        state.spec.points.insert(2, cell(4.0, 0.0, 4.0));
        assert_eq!(state.full_spec().form, Form::Spline);
        assert!(state.handles().iter().all(|(h, _)| *h != Handle::Rise));
    }

    #[test]
    fn a_form_is_measured_once_the_mouse_is_let_go() {
        let mut state = State::new();
        state.form = Menu::Sphere;
        state.preset();
        state.refresh(|| 0.0);
        assert!(state.built.solid > 0.0 && !state.built.unmeasured);
        // dragged: bricks, and no measurement
        state.busy = true;
        state.spec.radius += 2.0;
        assert!(state.refresh(|| 0.0));
        assert!(state.built.unmeasured && state.built.solid == 0.0 && !state.built.bricks.is_empty());
        let bricks = state.built.bricks.clone();
        assert!(!state.refresh(|| 0.0), "nothing changed, and it is still being dragged");
        // let go: the same bricks, measured
        state.busy = false;
        assert!(state.refresh(|| 0.0));
        assert!(!state.built.unmeasured && state.built.solid > 0.0 && state.built.error > 0.0);
        assert_eq!(state.built.bricks, bricks);
        assert!(!state.refresh(|| 0.0));
    }

    #[test]
    fn reshaping_a_form_into_its_neighbour_joins_them_and_leaves_the_neighbour_where_it_was() {
        let mut state = State::new();
        state.form = Menu::Sphere;
        state.preset();
        state.spec.radius = 4.5;
        state.refresh(|| 0.0);
        let mut ball = State::new();
        ball.form = Menu::Sphere;
        ball.preset();
        ball.spec.radius = 4.5;
        state.add_form(ball.full_spec());
        state.refresh(|| 0.0);
        let overlap = |state: &State| Standing::new(&state.others[0].built.bricks, state.others[0].place).meets(cells_of(&state.built.bricks), state.place);
        assert!(!overlap(&state) && !state.joined());
        let (was, bricks) = (state.others[0].place, state.others[0].built.bricks.clone());
        // grown until it would swallow half of the other: the other stays put, whole, and the two are joined by a smooth union
        state.spec.radius = 12.5;
        assert!(state.refresh(|| 0.0));
        assert!(overlap(&state) && state.spec.blend == Some(SMOOTH_BLEND));
        assert_eq!((state.others[0].place, &state.others[0].built.bricks), (was, &bricks), "the other form moved or changed");
        // shrunk clear of it again, the join is let go
        state.spec.radius = 4.5;
        assert!(state.refresh(|| 0.0));
        assert!(!overlap(&state) && !state.joined());
    }

    /// Alt + click on any form but grass adds no point, and leaves the
    /// form as it was: added points were removed from every form but the
    /// lawn's terrain, because they gave bad results there.
    #[test]
    fn alt_click_adds_a_point_to_no_form_but_grass() {
        use brickloft_core::tree::Kind;
        let mut state = State::new();
        for form in [Menu::Arch, Menu::Circle, Menu::Spline, Menu::Sphere, Menu::Revolve, Menu::Pyramid, Menu::Cube, Menu::Plant, Menu::Furniture, Menu::Maze] {
            state.form = form;
            state.preset();
            assert!(state.refresh(|| 0.0) && state.problem.is_none(), "{form:?}: {:?}", state.problem);
            let (spec, bricks) = (state.spec.clone(), state.built.bricks.clone());
            // clicked where its first dot is
            let on = state.spec.points[0] + state.standing();
            assert!(!state.can_pull() && state.add_pull(on).is_none(), "{form:?} took a point");
            assert!(state.spec == spec && !state.refresh(|| 0.0) && state.built.bricks == bricks, "{form:?} changed");
        }
        // a hedge and reeds, which a point once bent, take none either; a lawn takes a touch
        state.form = Menu::Plant;
        state.preset();
        for kind in [Kind::Hedge, Kind::Reeds, Kind::Oak] {
            state.usual_tree(kind);
            state.refresh(|| 0.0);
            let on = state.spec.points[1.min(state.spec.points.len() - 1)] + state.standing();
            assert!(!state.can_pull() && state.add_pull(on).is_none() && state.spec.pulls.is_empty(), "{kind:?}");
        }
        state.form = Menu::Landscape;
        state.preset();
        state.refresh(|| 0.0);
        let on = state.spec.points[1] + state.standing();
        assert!(state.can_pull() && state.add_pull(on).is_some() && state.spec.pulls.len() == 1);
        // and a lawn made a plant loses its touches, which no other form may have
        state.form = Menu::Plant;
        state.usual_tree(Kind::Hedge);
        assert!(state.spec.pulls.is_empty());
    }

    /// The user, 2026-11-20: "Switching from 'Stained Glass' to
    /// 'Medallions' doesn't reset the colour palette so the medallions get
    /// stained glass semi-transparent colours. Same happens when switching
    /// to hedge." A texture comes in its own colours, alpha and all; and
    /// glass left for none keeps colours of the player's own, made solid.
    #[test]
    fn a_texture_chosen_comes_in_its_own_colours_and_leaving_glass_leaves_no_glass() {
        use brickloft_core::glass::{Glass, Kind};
        let medallions = brickloft_core::pattern::STYLES.iter().position(|s| s.name == "medallions").unwrap();
        let stained = |state: &mut State| {
            state.set_texture(Texture::Glass);
            state.spec.glass = Some(Glass { kind: Kind::Stained, ..Glass::USUAL });
            state.paint.colours = crate::paint::palette("stained glass");
        };
        let solid = |state: &State| state.paint.colours.iter().all(|c| c[3] == 255);
        for (to, name) in [(Texture::Mosaic(medallions), "medallions"), (Texture::Hedge, "hedge")] {
            let mut state = State::new();
            state.form = Menu::Arch;
            state.preset();
            stained(&mut state);
            state.set_texture(to);
            assert_eq!(state.paint.colours, crate::paint::palette(name), "stained glass to {name}");
            assert!(solid(&state), "{name}");
            // and in colours of the player's own, see-through ones among them: still the new texture's
            stained(&mut state);
            state.paint.colours[1] = [10, 200, 30, 90];
            state.set_texture(to);
            assert_eq!(state.paint.colours, crate::paint::palette(name), "the player's own glass colours to {name}");
        }
        // glass's own set, to none: the plain colour
        let mut state = State::new();
        state.form = Menu::Circle;
        state.preset();
        stained(&mut state);
        state.set_texture(Texture::None);
        assert_eq!(state.paint, Paint::default());
        // the player's own, to none: kept, and solid
        stained(&mut state);
        state.paint.colours[1] = [10, 200, 30, 90];
        state.set_texture(Texture::None);
        assert_eq!(state.paint.colours[1], [10, 200, 30, 255]);
        assert!(solid(&state) && state.spec.glass.is_none());
    }

    /// The user, 2026-11-20: switching from Hedge to another texture "fails
    /// to revert the differences to the form that 'Hedge' makes". What a
    /// texture raised is put back when it is left, but a value the player
    /// changed since is theirs; and glass's own raise is put back as well,
    /// before the next texture makes its own.
    #[test]
    fn leaving_hedge_or_glass_puts_back_what_choosing_it_changed() {
        let mut state = State::new();
        state.form = Menu::Arch;
        state.preset();
        let (thick, depth, tree) = (state.spec.thick, state.spec.depth, state.spec.tree);
        assert!(thick < brickloft_core::maze::LEAST_HEDGE && (depth as f64) < brickloft_core::maze::LEAST_HEDGE, "the arch starts thinner than a hedge, or this tests nothing");
        state.set_texture(Texture::Hedge);
        assert!(state.spec.thick > thick && state.spec.depth > depth && state.spec.tree.kind == brickloft_core::tree::Kind::Hedge);
        state.set_texture(Texture::None);
        assert_eq!((state.spec.thick, state.spec.depth, state.spec.tree), (thick, depth, tree), "hedge to none");
        // hedge to glass: the hedge's sizes put back first, then glass's own raise of Thickness alone
        state.set_texture(Texture::Hedge);
        state.set_texture(Texture::Glass);
        assert_eq!((state.spec.thick, state.spec.depth), (4.0_f64.max(thick), depth), "hedge to glass");
        state.set_texture(Texture::Mosaic(0));
        assert_eq!((state.spec.thick, state.spec.depth), (thick, depth), "glass to a mosaic");
        // a size the player changed while it was hedge is theirs
        state.set_texture(Texture::Hedge);
        state.spec.depth = 20;
        state.set_texture(Texture::Stones);
        assert_eq!((state.spec.thick, state.spec.depth), (thick, 20));
        // a maze's hedge walls the same
        let mut maze = State::new();
        maze.form = Menu::Maze;
        maze.preset();
        let (thick, tree) = (maze.spec.thick, maze.spec.tree);
        maze.set_texture(Texture::Hedge);
        assert!(maze.spec.maze.hedge && maze.spec.thick > thick);
        maze.set_texture(Texture::Mosaic(3));
        assert_eq!((maze.spec.thick, maze.spec.tree, maze.spec.maze.hedge), (thick, tree, false));
        // and what was raised on one form is not put back on another
        state.set_texture(Texture::Hedge);
        state.form = Menu::Circle;
        state.preset();
        assert_eq!(state.raised, None);
    }

    /// Glass chosen on a ring, which takes none, ticks its Fill and says so
    /// (the user's rule for a fallback: say it, and set the control to what
    /// is built); the glass left, the ring is a ring again. And Fill
    /// unticked on a glazed circle is ticked again, with the same note.
    #[test]
    fn glass_on_a_ring_ticks_fill_says_why_and_leaving_it_unticks_it() {
        let mut state = State::new();
        state.form = Menu::Circle;
        state.preset();
        assert!(!state.spec.fill, "the circle starts as a ring, or this tests nothing");
        state.set_texture(Texture::Glass);
        assert!(state.spec.fill && state.glass_note().is_some_and(|why| why.contains("ring")), "{:?}", state.glass_note());
        state.set_texture(Texture::None);
        assert!(!state.spec.fill && state.spec.glass.is_none());
        state.set_texture(Texture::Glass);
        state.spec.fill = false;
        state.refresh(|| 0.0);
        assert!(state.spec.fill && state.glass_note().is_some_and(|why| why.contains("Fill is ticked")), "{:?}", state.glass_note());
    }

    /// One Climate list (the user, 2026-11-20: "there should just be one
    /// climate dropdown"): a climate sets the ground's colours and what
    /// Randomize plants; Autumn and Winter plant the temperate kinds, in
    /// their season's colours where a kind has them, Winter under a frozen
    /// pond and with no flowers; Tropical never plants a sunflower or a
    /// cherry; colours of the player's own are replaced, with a note; and a
    /// lawn saved with a climate and a set of colours opens as one climate.
    #[test]
    fn one_climate_list_sets_the_ground_and_the_plants() {
        use brickloft_core::grass::land::Climate;
        use brickloft_core::tree::Kind;
        let sets = crate::paint::palettes("grass");
        let lawn = || {
            let mut state = State::new();
            state.form = Menu::Landscape;
            state.preset();
            state.refresh(|| 0.0);
            state
        };
        let temperate = [Kind::Birch, Kind::Cherry, Kind::Oak, Kind::Beech, Kind::Pine, Kind::ScotsPine, Kind::Willow, Kind::Boxwood, Kind::Hydrangea, Kind::Tulip, Kind::Daffodil, Kind::Daisy, Kind::Peony, Kind::Sunflower, Kind::Petunia, Kind::Bed, Kind::FlyAgaric, Kind::Porcini, Kind::Chanterelle, Kind::Bracket];
        for (climate, set) in [(Climate::Autumn, 3), (Climate::Winter, 4), (Climate::Tropical, 7)] {
            let mut state = lawn();
            state.set_climate(climate);
            assert_eq!((state.paint.colours.clone(), state.spec.grass.frozen), (sets[set].clone(), climate == Climate::Winter), "{climate:?}");
            assert!(state.climate_note.is_none(), "{climate:?}: the lawn's own colours are no colours of the player's");
            let made = state.randomize_lawn(2, 100).unwrap();
            let kinds: Vec<Kind> = made.plants.iter().map(|p| p.0).collect();
            assert!(!kinds.is_empty(), "{climate:?}: nothing planted");
            if climate == Climate::Tropical {
                assert!(!kinds.iter().any(|k| matches!(k, Kind::Sunflower | Kind::Cherry)), "{climate:?}: {kinds:?}");
                continue;
            }
            let grows = |k: &Kind| temperate.contains(k);
            assert!(kinds.iter().all(grows), "{climate:?}: {kinds:?}");
            // (a beech or a birch in its autumn set; a pine under snow)
            let mut seen = 0;
            for item in state.others.iter().filter(|o| o.spec.form == Form::Tree) {
                let sets_of = crate::paint::palettes(brickloft_core::tree::KINDS[item.spec.tree.kind as usize].1);
                // (as `plant_form` chooses a season's set, for the kinds that have one)
                let seasonal: &[usize] = match (climate, item.spec.tree.kind) {
                    (Climate::Autumn, Kind::Beech | Kind::Birch) => &[1],
                    (Climate::Autumn, Kind::Oak) => &[1, 2],
                    (Climate::Autumn, Kind::Willow) => &[2],
                    (Climate::Autumn, Kind::Cherry) => &[5],
                    (Climate::Winter, Kind::Pine | Kind::ScotsPine) => &[1],
                    (Climate::Winter, Kind::Cherry | Kind::Hydrangea) => &[2],
                    _ => &[],
                };
                if !seasonal.is_empty() {
                    assert!(seasonal.iter().any(|set| item.paint.colours == sets_of[*set]), "{climate:?}: a {:?} out of season", item.spec.tree.kind);
                    seen += 1;
                }
            }
            assert!(seen > 0, "{climate:?}: no tree of a season's colours was planted, or this tests nothing");
            if climate == Climate::Winter {
                assert!(!kinds.iter().any(|k| k.plant().category == brickloft_core::tree::Category::Flower), "flowers under snow: {kinds:?}");
            }
        }
        // the player's own colours, replaced with a note
        let mut state = lawn();
        state.paint.colours[1] = [1, 2, 3, 255];
        state.set_climate(Climate::Desert);
        assert_eq!(state.paint.colours, sets[6]);
        assert!(state.climate_note.as_ref().is_some_and(|(c, note)| *c == Climate::Desert && note.contains("own")));
        // a lawn saved with its colours in the Winter set and its climate temperate opens as Winter, frozen; one in colours of its own keeps its climate
        let mut saved = lawn().full_spec();
        saved.grass.climate = Climate::Temperate;
        let winter = Paint { mode: crate::paint::Mode::Pattern, colours: sets[4].clone(), ..Paint::default() };
        let mut own = winter.clone();
        own.colours[0] = [9, 9, 9, 255];
        let desert = Spec { grass: brickloft_core::grass::Grass { climate: Climate::Desert, ..saved.grass }, ..saved.clone() };
        let text = crate::store::describe(&[(saved, winter, [0; 3]), (desert, own, [0; 3])]);
        let read = crate::store::forms_in(&text).unwrap();
        assert_eq!((read[0].0.grass.climate, read[0].0.grass.frozen), (Climate::Winter, true));
        assert_eq!(read[1].0.grass.climate, Climate::Desert);
        // and an old colour set's name is a climate's word
        let old = brickloft_core::report::parse_spec("form = landscape\npoints = 0.5,0.5,0.5\ngrass = 1,70,30,3,0,0,1,0,1,50,0,-1,1,50,0,100,100,1,lawn").unwrap();
        assert_eq!(old.grass.climate, Climate::Temperate);
    }

    /// A new landscape is about 144 by 96 (the user, 2026-11-20: "slightly
    /// wider"). Its rounded edge runs inside the four dots it starts with,
    /// so with the dots 144 by 96 apart it was 131 by 87; the dots are
    /// spread so that what is built is the size.
    #[test]
    fn a_new_landscape_is_about_144_by_96() {
        let mut state = State::new();
        state.form = Menu::Landscape;
        state.preset();
        state.refresh(|| 0.0);
        let (lo, hi) = state.bounds.expect("a lawn with no bricks");
        let size = [hi[0] - lo[0], hi[1] - lo[1]];
        assert!((size[0] - 144).abs() <= 2 && (size[1] - 96).abs() <= 2, "{size:?}");
    }

    #[test]
    fn reset_puts_back_the_sizes_and_choices_as_well_as_the_dots() {
        let mut state = State::new();
        state.form = Menu::Pyramid;
        state.preset();
        let dots = state.spec.points.clone();
        state.spec.points[0] += DVec3::new(3.0, 0.0, 2.0);
        // Reset puts back the sizes and choices too, not only the dots
        state.spec.stretch = DVec3::new(2.0, 0.5, 1.0);
        state.spec.symmetric = true;
        state.spec.mirror = [true, true, false];
        state.spec.flip = [true, false, true];
        state.spec.radius = 31.0;
        let fit = (state.spec.simplify, state.spec.budget);
        state.reset();
        let fresh = Spec::default();
        assert_eq!((state.spec.stretch, state.spec.symmetric, state.spec.flip), (fresh.stretch, fresh.symmetric, fresh.flip));
        assert_eq!(state.spec.mirror, fresh.mirror);
        assert_eq!(state.spec.radius, fresh.radius.floor() + 0.5, "a pyramid starts half a cell over a whole radius");
        assert_eq!(state.spec.points, dots);
        // and leaves how it is fitted alone
        assert_eq!((state.spec.simplify, state.spec.budget), fit);
        // The texture and the colours too (the user, 2026-11-20): to none,
        // and to the form's own colours, the plain colour for an arch, a
        // maze's plain walls' for a maze.
        for (form, to) in [(Menu::Arch, Texture::Glass), (Menu::Arch, Texture::Hedge), (Menu::Cube, Texture::Mosaic(1)), (Menu::Sphere, Texture::Glass), (Menu::Maze, Texture::Hedge)] {
            let mut state = State::new();
            state.form = form;
            state.preset();
            let fresh = state.paint.clone();
            state.set_texture(to);
            assert_ne!(state.paint, fresh, "{form:?} with {to:?} is in its starting colours, or this tests nothing");
            state.reset();
            assert_eq!(state.texture(), Texture::None, "{form:?} with {to:?}");
            assert_eq!(state.paint, fresh, "{form:?} with {to:?}");
        }
    }

    #[test]
    fn the_dots_near_a_dragged_one_go_with_it() {
        let mut state = State::new();
        state.form = Menu::Spline; // four points in a row, held in their upright plane
        state.preset();
        let was = state.spec.points.clone();
        let drag_up = |state: &mut State, by: f64| {
            let at = state.handles()[1].1;
            state.drag(Handle::Point(1), at + DVec3::new(0.0, -90.0, by), DVec3::Y, DVec3::Y);
        };
        // on its own
        state.follow = 0.0;
        drag_up(&mut state, 6.0);
        assert_eq!(state.spec.points[1], was[1] + DVec3::Z * 6.0);
        assert!([0, 2, 3].iter().all(|k| state.spec.points[*k] == was[*k]));
        // with its neighbours following: the nearer by more, none by more than it, none off the grid
        state.spec.points = was.clone();
        state.follow = 0.8;
        drag_up(&mut state, 6.0);
        let rose: Vec<f64> = (0..4).map(|k| state.spec.points[k].z - was[k].z).collect();
        assert_eq!(rose[1], 6.0);
        assert!(rose[0] > 0.0 && rose[2] > 0.0 && rose[0] < 6.0 && rose[2] < 6.0, "{rose:?}");
        assert!(rose[3] <= rose[2], "{rose:?}");
        assert!(state.spec.points.iter().all(|p| (p.z - 0.5).fract() == 0.0 && p.y == was[0].y), "{:?}", state.spec.points);
        assert!(state.refresh(|| 0.0) && state.problem.is_none());
    }

    #[test]
    fn a_turned_form_shows_its_dots_where_it_now_is_and_is_dragged_by_them() {
        let mut state = State::new(); // an arch, standing up along z across x
        state.refresh(|| 0.0);
        let tall = state.bounds.unwrap().1[2] - state.bounds.unwrap().0[2];
        let rise_before = state.arch_rise();
        // a quarter turn about x lays it down along y
        state.turn(0, false);
        assert!(state.refresh(|| 0.0) && state.problem.is_none());
        let (lo, hi) = state.bounds.unwrap();
        assert_eq!(hi[1] - lo[1], tall, "it is not lying along y");
        // its crown's dot is at the crown as it lies: out along y, not up
        let (_, crown) = *state.handles().iter().find(|h| h.0 == Handle::Rise).unwrap();
        let (_, foot) = state.handles()[0];
        assert!((crown.y - foot.y).abs() > rise_before - 1.0 && (crown.z - foot.z).abs() < 1.0, "crown {crown:?}, foot {foot:?}");
        // pulled three cells further out along y, it is three cells taller as an arch
        let further = crown + DVec3::Y * 3.0 * (crown.y - foot.y).signum();
        state.drag(Handle::Rise, further + DVec3::Z * 80.0, -DVec3::Z, -DVec3::Z);
        assert!((state.arch_rise() - (rise_before + 3.0)).abs() <= 0.5, "rise {} from {rise_before}", state.arch_rise());
        // four turns bring it back
        for _ in 0..3 {
            state.turn(0, false);
        }
        assert_eq!(state.spec.turned, brickloft_core::shapes::UPRIGHT);
        state.turn(2, false);
        state.turn(2, true);
        assert_eq!(state.spec.turned, brickloft_core::shapes::UPRIGHT);
    }

    #[test]
    fn a_maze_starts_at_its_usual_size_with_dots_for_its_radius_and_wall_height() {
        use brickloft_core::maze::{Maze, USUAL_HEIGHT, USUAL_SIZE};
        let mut state = State::new();
        state.spec.maze.seed = 5;
        state.form = Menu::Maze;
        state.preset();
        assert_eq!((state.spec.radius, state.spec.thick, state.spec.rise), (USUAL_SIZE.0, USUAL_SIZE.1, Some(USUAL_HEIGHT)));
        assert_eq!(state.spec.maze, Maze { seed: 5, ..Maze::default() }, "the seed is not kept, or the rest is not as a maze starts");
        assert_eq!((state.paint.mode, &state.paint.colours), (crate::paint::Mode::Pattern, &crate::paint::maze_palettes("none")[0]));
        assert_eq!(state.full_spec().form, Form::Maze);
        assert!(state.refresh(|| 0.0) && state.problem.is_none(), "{:?}", state.problem);
        // a dot at its middle, one over it at the top of the walls and one on the rim, half way up
        let dots = state.handles();
        assert_eq!(dots.iter().map(|d| d.0).collect::<Vec<_>>(), [Handle::Point(0), Handle::Rise, Handle::Radius]);
        let (top, rim) = (dots[1].1, dots[2].1);
        assert_eq!((top.x, top.y, top.z), (0.5, 0.5, USUAL_HEIGHT));
        assert_eq!((rim.x, rim.y, rim.z), (0.5 + USUAL_SIZE.0, 0.5, USUAL_HEIGHT / 2.0));
        let high = |state: &State| state.built.bricks.iter().map(|b| b.min[2] + b.ext[2]).max().unwrap();
        let far = |state: &State| state.built.bricks.iter().map(|b| b.min[0] + b.ext[0]).max().unwrap();
        // (the outside of the rim wall is half a thickness past the dot, which stands in the middle of a cell; the bricks end on the cell boundary at or within it)
        let outside = |radius: f64| (0.5 + radius + USUAL_SIZE.1 / 2.0).floor() as i32;
        assert_eq!((high(&state), far(&state)), (USUAL_HEIGHT as i32, outside(USUAL_SIZE.0)), "the dots are not where the bricks end");
        // the top dot dragged down ten cells lowers the walls by ten, and the bricks follow
        let eye = DVec3::new(0.5, -400.0, top.z);
        state.drag(Handle::Rise, eye, (top - DVec3::Z * 10.0 - eye).normalize(), DVec3::Y);
        assert_eq!(state.spec.rise, Some(USUAL_HEIGHT - 10.0));
        // with a floor under them the walls are as tall as they were, and the dot is at their top
        state.spec.maze.floor = 2;
        assert!(state.refresh(|| 0.0) && state.problem.is_none(), "{:?}", state.problem);
        assert_eq!((high(&state), state.handles()[1].1.z), (USUAL_HEIGHT as i32 - 8, USUAL_HEIGHT - 8.0));
        let top = state.handles()[1].1;
        state.drag(Handle::Rise, DVec3::new(0.5, -400.0, top.z), (top + DVec3::Z * 3.0 - DVec3::new(0.5, -400.0, top.z)).normalize(), DVec3::Y);
        assert_eq!(state.spec.rise, Some(USUAL_HEIGHT - 7.0));
        // the rim dot dragged out thirty cells makes the maze thirty larger: wider corridors, the same rings
        let eye = DVec3::new(rim.x, -400.0, rim.z);
        state.drag(Handle::Radius, eye, (rim + DVec3::X * 30.0 - eye).normalize(), DVec3::Y);
        assert_eq!((state.spec.radius, state.spec.maze.rings), (USUAL_SIZE.0 + 30.0, Maze::default().rings));
        assert!(state.refresh(|| 0.0) && state.problem.is_none(), "{:?}", state.problem);
        assert_eq!(far(&state), outside(USUAL_SIZE.0 + 30.0));
        // dragged in until its walls no longer fit, they are built thinner (see `brickloft_core::maze::Layout::new`)
        state.spec.radius = 30.0;
        assert!(state.refresh(|| 0.0) && state.problem.is_none(), "{:?}", state.problem);
        // and further, until no wall leaves a corridor, it is not built and says why; the last maze stands
        let bricks = state.built.bricks.len();
        state.spec.radius = 18.0;
        state.refresh(|| 0.0);
        assert!(state.problem.as_deref().is_some_and(|why| why.contains("corridors")), "{:?}", state.problem);
        assert_eq!(state.built.bricks.len(), bricks);
        // no points are added to a maze, and nothing about it is searched for
        assert!(!state.can_pull() && state.tunable(None).is_empty());
    }

    #[test]
    fn a_tree_starts_at_its_usual_size_with_dots_for_its_height_and_spread() {
        use brickloft_core::tree::{Kind, Tree};
        let mut state = State::new();
        state.form = Menu::Plant;
        state.preset();
        let (height, spread) = Tree::usual_size(Kind::Pine);
        assert_eq!((state.spec.rise, state.spec.radius, state.floor_gap), (Some(height), spread, 0.0));
        assert_eq!(state.paint.mode, crate::paint::Mode::Pattern);
        assert_eq!(state.full_spec().form, Form::Tree);
        // small, for the rest: a dot at the foot, one at the top and one at the side
        (state.spec.rise, state.spec.radius) = (Some(30.0), 10.0);
        assert!(state.refresh(|| 0.0) && state.problem.is_none(), "{:?}", state.problem);
        let dots = state.handles();
        assert_eq!(dots.iter().map(|d| d.0).collect::<Vec<_>>(), [Handle::Point(0), Handle::Rise, Handle::Radius]);
        let top = dots[1].1;
        assert_eq!((top.x, top.y, top.z), (0.5, 0.5, 30.0), "the top dot is not at the top of the tree");
        // the top dot dragged up six cells makes it six taller, and stops at the least a tree can be
        let eye = DVec3::new(0.5, -200.0, 30.0);
        state.drag(Handle::Rise, eye, (top + DVec3::Z * 6.0 - eye).normalize(), DVec3::Y);
        assert_eq!(state.spec.rise, Some(36.0));
        state.drag(Handle::Rise, eye, (top - DVec3::Z * 29.0 - eye).normalize(), DVec3::Y);
        assert_eq!(state.spec.rise, Some(brickloft_core::tree::LEAST_HEIGHT));
        // the side dot sets its spread
        let side = state.handles()[2].1;
        let eye = DVec3::new(side.x, -200.0, side.z);
        state.drag(Handle::Radius, eye, (side + DVec3::X * 4.0 - eye).normalize(), DVec3::Y);
        assert_eq!(state.spec.radius, 14.0);
        assert!(state.refresh(|| 0.0) && state.problem.is_none(), "{:?}", state.problem);
        // no points are added to a tree, and nothing about it is searched for
        assert!(!state.can_pull() && state.tunable(None).is_empty());
        // another kind comes at its own size and in its own colours, and is the same tree when come back to
        state.spec.tree.seed = 9;
        state.usual_tree(Kind::Oak);
        assert_eq!((state.spec.tree, state.spec.rise), (Tree { seed: 9, ..Tree::of(Kind::Oak) }, Some(Tree::usual_size(Kind::Oak).0)));
        assert_eq!(state.paint.colours, crate::paint::palette("oak"));
        // every set of colours has a colour for each of a tree's eight parts, and a name
        for kind in brickloft_core::tree::KINDS.map(|k| k.1) {
            // (grass has six more, for its cliffs and the white water under a fall)
            assert!(crate::paint::palettes(kind).iter().all(|set| set.len() == if kind == "grass" { 14 } else { 8 }), "{kind}");
            assert_eq!(crate::paint::palettes(kind).len(), crate::paint::tree_palette_names(kind).len(), "{kind}");
        }
    }

    #[test]
    fn a_hedge_is_bent_by_its_dots_and_narrowed_without_changing_its_length() {
        use brickloft_core::tree::Kind;
        let mut state = State::new();
        state.form = Menu::Plant;
        state.preset();
        state.usual_tree(Kind::Hedge);
        // three dots along its line, then its height and its thickness; the thickness dot out to one side of the line
        let dots = state.handles();
        assert_eq!(dots.iter().map(|d| d.0).collect::<Vec<_>>(), [Handle::Point(0), Handle::Point(1), Handle::Point(2), Handle::Rise, Handle::Radius]);
        let (middle, side) = (dots[1].1, dots[4].1);
        assert!((side.y - middle.y).abs() == state.spec.radius && side.x == middle.x, "the thickness dot is at {side}, the middle of the line at {middle}");
        assert!(state.refresh(|| 0.0) && state.problem.is_none(), "{:?}", state.problem);
        let long = |state: &State| { let b = state.bounds.unwrap(); ((b.1[0] - b.0[0]) as f64, (b.1[1] - b.0[1]) as f64) };
        let before = long(&state);
        assert!((before.0 - 72.0).abs() < 6.0 && (before.1 - 24.0).abs() < 4.0, "{before:?}");
        // widened, it is wider and no longer: the fault was that it grew longer with every step wider
        let eye = DVec3::new(side.x, side.y, 300.0);
        state.drag(Handle::Radius, eye, (side + DVec3::Y * 28.0 * (side.y - middle.y).signum() - eye).normalize(), -DVec3::Z);
        assert_eq!(state.spec.radius, 40.0);
        assert!(state.refresh(|| 0.0) && state.problem.is_none());
        let wide = long(&state);
        assert!((wide.0 - before.0).abs() <= 2.0 * 30.0 && wide.0 < 140.0 && wide.1 > 70.0, "wide it is {wide:?}, from {before:?}");
        // and narrowed again it is as it was
        let side = state.handles()[4].1;
        let eye = DVec3::new(side.x, side.y, 300.0);
        state.drag(Handle::Radius, eye, (side - DVec3::Y * 28.0 * (side.y - middle.y).signum() - eye).normalize(), -DVec3::Z);
        assert_eq!(state.spec.radius, 12.0);
        assert!(state.refresh(|| 0.0));
        assert_eq!(long(&state), before);
        // its middle dot dragged aside bends it: it now reaches where a straight hedge does not
        let eye = DVec3::new(middle.x, middle.y, 300.0);
        state.drag(Handle::Point(1), eye, (middle + DVec3::Y * 30.0 - eye).normalize(), -DVec3::Z);
        assert_eq!(state.spec.points[1].y - state.spec.points[0].y, 30.0);
        assert_eq!(state.spec.points[1].z, state.spec.points[0].z, "the dot left the ground");
        assert!(state.refresh(|| 0.0) && state.problem.is_none());
        assert!(long(&state).1 > before.1 + 20.0, "{:?}", long(&state));
        // no point is added to it: only grass takes one
        let on = state.built.path[state.built.path.len() / 4];
        assert!(state.add_pull(on + state.standing()).is_none() && state.spec.pulls.is_empty());
        // a hedge given one point and a stretch, as MCP may give one: it is laid as long as the stretch says, with its ends as dots
        let old = Spec { form: Form::Tree, points: vec![cell(0.0, 0.0, 0.0)], radius: 10.0, rise: Some(30.0), stretch: DVec3::new(6.0, 1.0, 1.0), tree: brickloft_core::tree::Tree::of(Kind::Hedge), ..Spec::default() };
        state.load_spec(old);
        assert_eq!((state.spec.points.len(), state.spec.points[2].x - state.spec.points[0].x, state.spec.stretch), (3, 120.0, DVec3::ONE));
        // a lawn: a point added where it is clicked, and lifted, raises the ground there
        state.form = Menu::Landscape;
        state.preset();
        assert!(state.refresh(|| 0.0) && state.problem.is_none(), "{:?}", state.problem);
        let flat = state.bounds.unwrap().1[2];
        // a touch of the brush where it is clicked: as wide as the brush is, at height 0, and raised as far as it is dragged up from the click
        // (a new lawn has cliffs at their middle setting)
        assert_eq!(state.spec.grass.cliffs, 2);
        state.brush = Brush { range: 20.0, action: Action::Elevation, sharp: false };
        let clicked = DVec3::new(10.5, 3.5, 2.0) + state.standing();
        let handle = state.add_pull(clicked).expect("grass could not be touched");
        assert_eq!((state.spec.pulls[0].1, state.touched), (DVec3::new(20.0, 0.0, 0.0), None));
        drag_from_click(&mut state, handle, clicked, 6.0);
        assert_eq!(state.spec.pulls[0].1, DVec3::new(20.0, 0.0, 6.0));
        // (the button let go: taken hold of again, the touch is dragged by its dot)
        state.held_touch = None;
        state.touch_anchor = None;
        // A sharp edge is the brush's, for touches still to be made: ticked, the touch already made is as it was, and the next has it (32 in its middle number, and 48 if it flattens).
        {
            let mut sharp = State::new();
            sharp.form = Menu::Landscape;
            sharp.preset();
            sharp.refresh(|| 0.0);
            sharp.brush = Brush { range: 12.0, action: Action::Elevation, sharp: false };
            // (each raised 9, as a drag up from the click raises it)
            sharp.add_pull(DVec3::new(-10.5, 0.5, 2.0) + sharp.standing()).unwrap();
            sharp.spec.pulls[0].1.z = 9.0;
            sharp.brush.sharp = true;
            sharp.add_pull(DVec3::new(10.5, 0.5, 2.0) + sharp.standing()).unwrap();
            sharp.spec.pulls[1].1.z = 9.0;
            sharp.brush.action = Action::Flatten;
            sharp.add_pull(DVec3::new(10.5, 0.5, 2.0) + sharp.standing()).unwrap();
            assert_eq!(sharp.spec.pulls.iter().map(|touch| (touch.1.x, touch.1.y)).collect::<Vec<_>>(), [(12.0, 0.0), (12.0, SHARP), (12.0, SHARP + FLATTENS)]);
            assert_eq!(sharp.spec.pulls[2].1.z, 9.0, "flattened to the height of the table it was touched on");
            // the sharp one is a table: as high three quarters of the way out as at its middle, where the eased one has fallen most of the way
            sharp.spec.pulls.truncate(2);
            let high = |x: f64| brickloft_core::spec::grass_ground(&sharp.spec, DVec3::new(x, 0.5, 0.5) + sharp.standing() * 0.0);
            assert!(high(10.5 + 9.0) == 9.0 && high(-10.5 + 9.0) < 2.0, "{} and {}", high(19.5), high(-1.5));
        }
        // its dot is on the hilltop, and dragged up it pushes harder: where it is and how wide stay as they were
        let at = state.handles().iter().find(|h| h.0 == handle).unwrap().1;
        assert_eq!(at.z - state.spec.points[0].z, 6.0);
        let eye = DVec3::new(at.x, -300.0, at.z);
        state.drag(handle, eye, (at + DVec3::Z * 8.0 - eye).normalize(), DVec3::Y);
        assert_eq!(state.spec.pulls[0], (DVec3::new(11.0, 4.0, 0.5), DVec3::new(20.0, 0.0, 14.0)));
        assert!(state.refresh(|| 0.0) && state.problem.is_none());
        assert!(state.bounds.unwrap().1[2] >= flat + 10, "{} high raised, {flat} flat", state.bounds.unwrap().1[2]);
        // pushed down beside it, a hollow in the hill; and flattened on its flank, a terrace at the height the flank had there
        state.brush = Brush { range: 10.0, action: Action::Elevation, sharp: false };
        let clicked = DVec3::new(16.5, 3.5, 2.0) + state.standing();
        let hollow = state.add_pull(clicked).unwrap();
        drag_from_click(&mut state, hollow, clicked, -4.0);
        state.held_touch = None;
        state.touch_anchor = None;
        assert_eq!(state.spec.pulls[1].1, DVec3::new(10.0, 0.0, -4.0));
        state.brush.action = Action::Flatten;
        let flank = brickloft_core::spec::grass_ground(&state.spec, DVec3::new(2.0, 4.0, 0.5));
        state.add_pull(DVec3::new(1.5, 3.5, 2.0) + state.standing()).unwrap();
        assert!(flank > 2.0 && state.spec.pulls[2].1.y != 0.0 && (state.spec.pulls[2].1.z - flank).abs() <= 0.25, "{:?}, flank {flank}", state.spec.pulls[2]);
        assert!(state.refresh(|| 0.0) && state.problem.is_none());
        // a stroke: with Ctrl held, the cursor moved 30 cells along the ground leaves a row of the same touch, 0.4 of its range apart
        state.brush = Brush { range: 10.0, action: Action::Elevation, sharp: false };
        let clicked = DVec3::new(-20.5, -5.5, 2.0) + state.standing();
        let begun = state.add_pull(clicked).unwrap();
        drag_from_click(&mut state, begun, clicked, 3.0);
        let had = state.spec.pulls.len();
        state.lift = true;
        for step in 1..=60 {
            let over = DVec3::new(-20.5 + step as f64, -5.5, 0.5) + state.standing();
            state.drag(begun, over + DVec3::Z * 200.0, -DVec3::Z, -DVec3::Z);
        }
        state.lift = false;
        state.held_touch = None;
        state.touch_anchor = None;
        let stroke = &state.spec.pulls[had - 1..];
        assert!(stroke.len() >= 13 && stroke.len() <= 17, "{} touches in a stroke of 60", stroke.len());
        assert!(stroke.iter().all(|t| t.1 == DVec3::new(10.0, 0.0, 3.0)) && stroke.windows(2).all(|w| (w[1].0.x - w[0].0.x - 4.0).abs() <= 1.0 && w[1].0.y == w[0].0.y), "{stroke:?}");
        assert!(state.refresh(|| 0.0) && state.problem.is_none());
        // and a patch takes touches up to its own most
        let had = state.spec.pulls.len();
        state.spec.pulls.resize(brickloft_core::spec::MOST_TOUCHES, state.spec.pulls[0]);
        assert!(state.add_pull(DVec3::new(0.5, 0.5, 2.0) + state.standing()).is_none());
        state.spec.pulls.truncate(had);
        // the line's dots moved, the touches stay as they are
        let before = state.spec.pulls.clone();
        let end = state.handles()[2].1;
        let eye = DVec3::new(end.x, end.y, 300.0);
        state.drag(Handle::Point(2), eye, (end + DVec3::X * 6.0 - eye).normalize(), -DVec3::Z);
        assert_eq!(state.spec.pulls, before);
        // a kind that does not lie along a line has one dot again, and no added points
        state.usual_tree(Kind::Oak);
        assert_eq!((state.spec.points.len(), state.spec.pulls.len()), (1, 0));
    }

    /// The mouse dragged straight up or down from where the grass was
    /// clicked (`clicked`, a place in the view), by `by`, while the button
    /// is still down: seen from the side, the cursor's ray level with
    /// where it is to be.
    /// The user, 2026-11-20: "When the camera is looking straight down,
    /// dragging down raises the land rather than lowering it." A touch of
    /// the brush made below the middle of a view straight down, and dragged
    /// down the screen, lowers the ground, and up raises it; and the same
    /// in a view at a slant, where the dot still follows the cursor. Each
    /// drag is the cursor's ray from the eye through a place on the screen,
    /// the screen's up being the camera's.
    #[test]
    fn a_touch_dragged_down_the_screen_lowers_the_ground_in_every_view() {
        // (the eye, which way it looks and its up; the touch; how far down the screen; the height it should come to, if exact)
        let straight_down = (DVec3::new(10.5, 40.5, 120.0), -DVec3::Z, DVec3::Y);
        let slant = DVec3::new(-1.0, 0.0, -1.0).normalize();
        let tilted = (DVec3::new(70.5, 3.5, 70.0), slant, DVec3::new(-1.0, 0.0, 1.0).normalize());
        for (name, (eye, view, up), exact) in [("straight down", straight_down, false), ("at a slant", tilted, true)] {
            for down in [8.0, -8.0] {
                let mut state = State::new();
                state.form = Menu::Landscape;
                state.preset();
                state.refresh(|| 0.0);
                state.brush = Brush { range: 20.0, action: Action::Elevation, sharp: false };
                state.camera_up = up;
                // (below the middle of the straight-down view: where the touch's own upright line runs down the screen)
                let clicked = DVec3::new(10.5, 3.5, 2.0) + state.standing();
                let handle = state.add_pull(clicked).unwrap();
                // the cursor moved down the screen: its ray through a place that far down from the click, in the plane facing the eye
                let to = clicked - (up - view * up.dot(view)).normalize() * down;
                for k in 1..=4 {
                    let at = clicked.lerp(to, k as f64 / 4.0);
                    state.drag(handle, eye, (at - eye).normalize(), view);
                }
                let height = state.spec.pulls[0].1.z;
                assert!(height * down < 0.0, "{name}: dragged {down} down the screen, the touch went to {height}");
                if exact {
                    // (at 45 degrees an upright step goes up the screen by 0.71 of itself, so the touch follows the cursor at 1.41 of its travel)
                    assert!((height + down * std::f64::consts::SQRT_2).abs() <= 1.0, "{name}: {height}");
                }
            }
        }
    }

    fn drag_from_click(state: &mut State, handle: Handle, clicked: DVec3, by: f64) {
        let to = clicked + DVec3::Z * by;
        let eye = DVec3::new(to.x, to.y - 300.0, to.z);
        state.drag(handle, eye, (to - eye).normalize(), DVec3::Y);
    }

    /// Elevation, the one mode the lawn's brush raises and lowers the
    /// ground with: a touch made at height 0, dragged down from where the
    /// grass was clicked, lowers the ground there by as much, and dragged
    /// up raises it. Saved as Push down and Push up saved one, with its
    /// height negative or positive.
    #[test]
    fn a_touch_dragged_down_lowers_the_ground_and_dragged_up_raises_it() {
        let mut state = State::new();
        state.form = Menu::Landscape;
        state.preset();
        assert!(state.refresh(|| 0.0) && state.problem.is_none(), "{:?}", state.problem);
        let (lowest, highest) = state.bounds.unwrap();
        let ground = |state: &State| brickloft_core::spec::grass_ground(&state.spec.snapped(), DVec3::new(11.0, 4.0, 0.5));
        let flat = ground(&state);
        state.brush = Brush { range: 14.0, action: Action::Elevation, sharp: false };
        // clicked on the grass a cell and a half over the lawn's foot: a touch at height 0, which changes nothing
        let clicked = DVec3::new(10.5, 3.5, 2.0) + state.standing();
        let handle = state.add_pull(clicked).unwrap();
        assert_eq!(state.spec.pulls, vec![(DVec3::new(11.0, 4.0, 0.5), DVec3::new(14.0, 0.0, 0.0))]);
        assert_eq!(ground(&state), flat);
        // the first small movement of the mouse is a small change, not the height of the grass clicked on
        drag_from_click(&mut state, handle, clicked, 0.4);
        assert!(state.spec.pulls[0].1.z.abs() <= 0.5, "{:?}", state.spec.pulls[0]);
        // dragged down 5: the ground there is 5 lower, and the lawn's bricks go deeper than they did
        drag_from_click(&mut state, handle, clicked, -5.0);
        assert_eq!(state.spec.pulls[0].1, DVec3::new(14.0, 0.0, -5.0));
        assert_eq!(ground(&state), flat - 5.0);
        assert!(state.refresh(|| 0.0) && state.problem.is_none(), "{:?}", state.problem);
        assert!(state.bounds.unwrap().0[2] < lowest[2], "the ground was not lowered: {:?} then {:?}", lowest, state.bounds.unwrap().0);
        // and on up, still holding the button: 7 above where it was clicked raises the ground 7
        drag_from_click(&mut state, handle, clicked, 7.0);
        assert_eq!((state.spec.pulls[0].1.z, ground(&state)), (7.0, flat + 7.0));
        assert!(state.refresh(|| 0.0) && state.bounds.unwrap().1[2] > highest[2]);
        // saved as a push up is, and read back the same; lowered, as a push down is
        let text = brickloft_core::report::spec_text(&state.full_spec());
        assert!(text.contains("\npulls = 11,4,0.5 > 14,0,7\n"), "{text}");
        state.spec.pulls[0].1.z = -5.0;
        let lowered = brickloft_core::report::parse_spec(&brickloft_core::report::spec_text(&state.full_spec())).unwrap();
        assert_eq!(lowered.pulls, vec![(DVec3::new(11.0, 4.0, 0.5), DVec3::new(14.0, 0.0, -5.0))]);
        // let go, and taken hold of again by its dot, it follows the dot
        state.held_touch = None;
        state.touch_anchor = None;
        let dot = state.handles().iter().find(|h| h.0 == handle).unwrap().1;
        let eye = DVec3::new(dot.x, dot.y - 300.0, dot.z - 2.0);
        state.drag(handle, eye, DVec3::Y, DVec3::Y);
        assert_eq!(state.spec.pulls[0].1.z, -7.0);
    }

    /// Own grid (the user, 2026-11-20): the form being edited, and any
    /// picked with it, onto a grid of their own where they stand, as one
    /// step to undo; the rings then turn them alone. A form with its grid
    /// to itself has nothing to move.
    #[test]
    fn a_form_moves_onto_a_grid_of_its_own_and_back_with_undo() {
        let mut state = State::new();
        state.refresh(|| 0.0);
        // three forms on one grid, turned and set somewhere
        state.add_copy();
        state.add_copy();
        let turned = [0.0, 0.0, 0.6, 0.8];
        state.set_grid(turned, [12.0, -4.0, 2.0]);
        state.refresh(|| 0.0);
        state.record();
        let (on, place) = (state.spec.on_grid, state.place);
        assert!(state.shares_grid());
        // the one being edited and one picked with it go; the third stays
        state.toggle_pick(0);
        assert!(state.own_grid());
        state.record();
        let moved = state.spec.on_grid;
        assert!(moved != on && state.others[0].spec.on_grid == moved && state.others[1].spec.on_grid == on);
        // where they stood, at the same angle: nothing moves on screen, and nothing is built again
        assert_eq!((state.spec.grid, state.spec.grid_at, state.place), (turned, [12.0, -4.0, 2.0], place));
        assert!(state.built_from.as_ref() == Some(&fitted(state.most_cells, &state.full_spec())));
        // the rings now turn the new grid alone
        state.set_grid(LEVEL, [0.0; 3]);
        assert!(state.others[0].spec.grid == LEVEL && state.others[1].spec.grid == turned);
        state.record();
        // one undo for the turn, one for the move, and the three share a grid again
        assert!(state.undo() && state.undo());
        let grids: Vec<u32> = std::iter::once(state.spec.on_grid).chain(state.others.iter().map(|o| o.spec.on_grid)).collect();
        assert!(grids.iter().all(|g| *g == on), "{grids:?}");
        assert!(state.redo());
        assert!(std::iter::once(&state.spec).chain(state.others.iter().map(|o| &o.spec)).filter(|s| s.on_grid == moved).count() == 2);
        // a form alone on its grid, or with all of it picked, has its own already
        let mut alone = State::new();
        assert!(!alone.shares_grid() && !alone.own_grid());
        alone.add_copy();
        alone.pick_all();
        assert!(!alone.shares_grid() && !alone.own_grid());
    }

    #[test]
    fn opening_a_save_replaces_the_workspace_and_can_be_undone() {
        let mut state = State::new();
        state.add_grid();
        state.spec.grid = [0.0, 0.0, 0.6, 0.8];
        state.paint.colours = vec![[9, 8, 7, 255]];
        let saved = state.forms();
        let mut other = State::new();
        other.add_copy();
        other.add_copy();
        let before = other.forms();
        other.open(saved.clone());
        assert_eq!(other.forms(), saved);
        assert_eq!((other.spec.grid, other.paint.colours.clone()), ([0.0, 0.0, 0.6, 0.8], vec![[9, 8, 7, 255]]));
        assert!(other.undo());
        assert_eq!(other.forms(), before);
    }

    #[test]
    fn a_dot_dragged_in_a_plane_seen_edge_on_moves_no_further_than_the_cursor() {
        let mut state = State::new(); // an arch across x, standing along z
        state.lock = Lock::Axis(0); // its dots move in y and z
        let at = state.dots().iter().find(|(h, _)| *h == Handle::Point(0)).unwrap().1;
        let before = state.spec.points[0];
        // looked at along y, from 50 away and a cell to one side: the plane
        // x = the dot's own is seen edge on. The cursor a hair to the side of
        // the dot met that plane 117 cells beyond it.
        let origin = at + DVec3::new(1.0, -50.0, 0.0);
        state.drag_alone(Handle::Point(0), origin, DVec3::new(-0.006, 1.0, 0.1).normalize(), DVec3::Y, DVec3::Z);
        let moved = state.spec.points[0] - before;
        assert_eq!(moved.x, 0.0, "the dot left its plane");
        assert!(moved.y.abs() <= 1.0 && (moved.z - 5.0).abs() <= 1.0, "the dot moved by {moved:?}");
    }

    #[test]
    fn an_arch_at_an_angle_is_lined_up_on_a_grid_of_its_own_where_it_stands() {
        let mut state = State::new(); // an arch across x
        state.add_copy(); // and another on the same grid
        let (from, to) = (cell(0.0, 0.0, 0.0), cell(6.0, 8.0, 0.0));
        state.spec.points = vec![from, to];
        state.refresh(|| 0.0);
        assert!(state.askew());
        let world = |state: &State, p: DVec3| out_of_grid(&state.spec, p + state.standing());
        let (was_from, was_to, cell_by_cell) = (world(&state, from), world(&state, to), state.built.bricks.len());
        assert!(state.line_up());
        state.refresh(|| 0.0);
        // along x within its grid, ten apart as before, and no longer askew
        let (a, b) = (state.spec.points[0], state.spec.points[1]);
        assert!(!state.askew() && a == from && b == from + DVec3::X * 10.0, "{a:?} {b:?}");
        // on a grid of its own, at the angle it stood at, with its feet where they were
        assert!(state.others.iter().all(|o| o.spec.on_grid != state.spec.on_grid));
        assert!((world(&state, a) - was_from).length() < 1e-9 && (world(&state, b) - was_to).length() < 1e-9, "{:?} {:?}", world(&state, a), world(&state, b));
        // and fitted as an outline: far fewer bricks than cell by cell
        assert!(state.problem.is_none() && state.built.bricks.len() * 2 < cell_by_cell, "{} bricks, {cell_by_cell} before", state.built.bricks.len());
        assert!(!state.line_up(), "an arch already lined up was turned again");
    }

    #[test]
    fn a_mosaic_is_coloured_as_its_pattern_has_it() {
        let mut state = State::new();
        state.spec = Spec { form: Form::Circle, points: vec![cell(0.0, 0.0, 0.0)], radius: 24.0, fill: true, depth: 1, mosaic: Some(brickloft_core::pattern::Mosaic { style: 1, size: 2, bevel: false, border: 1, seed: 3, mortar: true, sunk: false, stagger: -1, upright: false, uneven: [0; 2] }), ..Spec::default() };
        state.form = Menu::Circle;
        state.paint = Paint { mode: crate::paint::Mode::Pattern, colours: crate::paint::all_opaque(&crate::paint::MOSAIC), axis: 2, width: 2 };
        state.refresh(|| 0.0);
        assert!(state.problem.is_none(), "{:?}", state.problem);
        assert_eq!(state.built.shades.len(), state.built.bricks.len());
        let painted = state.painted();
        // each brick in the colour of its number, and more than one colour in use
        assert!(painted.iter().zip(&state.built.shades).all(|(brick, shade)| brick.1 == Some(crate::paint::opaque(crate::paint::MOSAIC[brickloft_core::pattern::colour_of(*shade, 4)]))));
        let colours: std::collections::HashSet<crate::paint::Rgba> = painted.iter().filter_map(|p| p.1).collect();
        assert!(colours.len() >= 3, "{} colours", colours.len());
        // a quarter turn and a flip leave each brick its colour
        let before: Vec<u8> = state.built.shades.clone();
        state.spec.flip = [true, false, false];
        state.refresh(|| 0.0);
        assert_eq!(state.built.shades, before);
    }

    #[test]
    fn a_form_moved_goes_into_another_and_gives_up_the_room_they_share_and_with_ctrl_stops_against_it() {
        let ball = |radius: f64| Spec { form: Form::Sphere, points: vec![cell(0.0, 0.0, 0.0)], radius, ..Spec::default() };
        let mut state = State::new();
        state.load_spec(ball(8.0));
        state.refresh(|| 0.0);
        state.add_form(ball(6.0));
        state.refresh(|| 0.0);
        // (the form being edited is the smaller ball, set down clear of the larger)
        let apart = [0, 1, 2].map(|k| state.others[0].place[k] - state.place[k]);
        let overlap = |state: &State| Standing::new(&state.others[0].built.bricks, state.others[0].place).meets(cells_of(&state.built.bricks), state.place);
        let boxes_meet = |all: &[Painted]| all.iter().enumerate().any(|(n, a)| all[n + 1..].iter().any(|b| a.2 != b.2 && (0..3).all(|k| 2 * a.0.min[k] + a.3[k] < 2 * (b.0.min[k] + b.0.ext[k]) + b.3[k] && 2 * b.0.min[k] + b.3[k] < 2 * (a.0.min[k] + a.0.ext[k]) + a.3[k])));
        // with Ctrl it stops against the other
        state.stack = true;
        state.move_by(apart, DVec3::ZERO);
        assert!(!overlap(&state) && !state.joined());
        let whole = state.painted().iter().filter(|b| b.2 == 0).count();
        // without it, it goes all the way in, most of the way to the other's middle, and is joined by a smooth union
        state.stack = false;
        let most = [0, 1, 2].map(|k| (state.others[0].place[k] - state.place[k]) * 2 / 3);
        state.move_by(most, DVec3::ZERO);
        assert!(overlap(&state) && state.spec.blend == Some(SMOOTH_BLEND), "it did not go in");
        // no brick's box overlaps a brick of the other form, and the joined one has lost bricks but not all
        let all = state.painted();
        assert!(!boxes_meet(&all), "two forms' bricks share room");
        // The other form is its own bricks away from the seam, and fitted
        // afresh at it: it was whole before the join was a refit, which
        // left a notch all round the seam where the joined form's sloped
        // bricks were left out.
        let own = &state.others[0].built.bricks;
        let kept = all.iter().filter(|b| b.2 == 1 && own.contains(&b.0)).count();
        assert!(kept > own.len() / 4 && kept < own.len(), "{kept} of the other form's {} bricks are its own", own.len());
        let left: i32 = all.iter().filter(|b| b.2 == 0).map(|b| b.0.ext.iter().product::<i32>()).sum();
        let had: i32 = state.built.bricks.iter().map(|b| b.ext.iter().product::<i32>()).sum();
        assert!(left > had / 4 && left < had, "{left} of {had} cells left, from {whole} bricks");
        // reshaping the other form does not push the joined one out of it
        state.activate(0);
        state.spec.radius = 9.0;
        state.refresh(|| 0.0);
        assert!(state.others[0].spec.blend.is_some() && Standing::new(&state.others[0].built.bricks, state.others[0].place).meets(cells_of(&state.built.bricks), state.place), "the joined form was pushed out");
        // moved with Ctrl, it is set clear again
        state.activate(0);
        state.stack = true;
        state.move_by([2, 0, 0], DVec3::ZERO);
        assert!(!overlap(&state) && !state.joined());
        assert!(!boxes_meet(&state.painted()));
    }

    /// A cube with a sphere moved into its corner, the sphere being edited
    /// and joined to it with a sharp crease, and the bricks of the two
    /// wherever they stand.
    fn a_sphere_in_a_cube() -> State {
        let mut state = a_cube();
        state.add_form(Spec { form: Form::Sphere, points: vec![cell(0.0, 0.0, 0.0)], radius: 10.0, fill: true, ..Spec::default() });
        state.refresh(|| 0.0);
        state.record();
        state.stack = false;
        let to = [0, 1, 2].map(|k| state.others[0].place[k] + [20, 8, 30][k] - state.place[k]);
        state.move_by(to, DVec3::ZERO);
        // (a sharp crease, the least blend, which the tests of a join compare others with)
        state.spec.blend = Some(0.0);
        state.stack = true;
        state.record();
        state
    }

    fn bricks_where_they_stand(state: &State) -> Vec<(CellBrick, [i32; 3], Option<crate::paint::Rgba>)> {
        let mut all: Vec<_> = state.painted().into_iter().map(|b| (b.0, b.3, b.1)).collect();
        all.sort_by_key(|(b, place, _)| (*place, b.min, b.ext, b.mask));
        all
    }

    #[test]
    fn a_join_and_its_blend_come_back_with_undo_and_with_a_save() {
        let mut state = a_sphere_in_a_cube();
        assert_eq!(state.spec.blend, Some(0.0));
        let sharp = bricks_where_they_stand(&state);
        // a blend rounds the join: more room is filled, and the bricks differ
        state.spec.blend = Some(4.0);
        state.record();
        let round = bricks_where_they_stand(&state);
        let room = |all: &[(CellBrick, [i32; 3], Option<crate::paint::Rgba>)]| all.iter().map(|b| b.0.volume()).sum::<f64>();
        assert!(room(&round) > room(&sharp) + 20.0, "a blend of 4 added {} cells to the join", room(&round) - room(&sharp));
        // undo takes the blend back and leaves the join; again, and the sphere is out of the cube
        assert!(state.undo());
        state.refresh(|| 0.0);
        assert_eq!(state.spec.blend, Some(0.0));
        assert!(bricks_where_they_stand(&state) == sharp, "undo did not bring the sharp join back");
        assert!(state.undo());
        state.refresh(|| 0.0);
        assert!(!state.joined());
        assert!(state.redo() && state.redo());
        state.refresh(|| 0.0);
        assert_eq!(state.spec.blend, Some(4.0));
        assert!(bricks_where_they_stand(&state) == round, "redo did not bring the blend back");
        // a save holds the join and its blend, and opening it builds the same bricks
        let saved = crate::store::describe(&state.forms());
        let mut opened = State::new();
        opened.open(crate::store::forms_in(&saved).unwrap());
        opened.refresh(|| 0.0);
        assert_eq!(opened.spec.blend, Some(4.0));
        assert!(bricks_where_they_stand(&opened) == round, "a save opened again is not the same bricks");
    }

    #[test]
    fn a_form_cut_out_of_another_builds_none_of_its_own_bricks_and_comes_back_with_undo_a_save_and_a_copy() {
        let mut state = a_sphere_in_a_cube();
        let joined = bricks_where_they_stand(&state);
        let room = |all: &[(CellBrick, [i32; 3], Option<crate::paint::Rgba>)]| all.iter().map(|b| b.0.volume()).sum::<f64>();
        let cube: f64 = state.others[0].built.bricks.iter().map(|b| b.volume()).sum();
        assert!(state.ghosts().is_empty());
        state.spec.carve = true;
        assert!(state.refresh(|| 0.0) || state.scene > 0);
        state.record();
        // the sphere is drawn as glass and none of it is built; the cube has a hollow where it stood
        let cut = bricks_where_they_stand(&state);
        assert!(state.painted().iter().all(|b| b.2 == 1), "a brick of the form cut out was built");
        assert_eq!(state.ghosts().len(), state.built.bricks.len());
        assert!(room(&cut) < cube - 200.0 && room(&cut) > cube / 2.0 && room(&joined) > cube + 200.0, "{} cells of a cube of {cube}, and {} joined", room(&cut), room(&joined));
        // undo and redo
        assert!(state.undo());
        state.refresh(|| 0.0);
        assert!(!state.spec.carve && bricks_where_they_stand(&state) == joined, "undo did not fill the hole");
        assert!(state.redo());
        state.refresh(|| 0.0);
        assert!(state.spec.carve && bricks_where_they_stand(&state) == cut, "redo did not cut it again");
        // a save, and a copy of both forms
        let mut opened = State::new();
        opened.open(crate::store::forms_in(&crate::store::describe(&state.forms())).unwrap());
        opened.refresh(|| 0.0);
        assert!(opened.spec.carve && bricks_where_they_stand(&opened) == cut, "a save opened again is not the same bricks");
        state.pick_all();
        let (bricks, forms) = state.copied();
        assert!(bricks.len() == cut.len() && forms.len() == 2 && forms[0].0.carve && forms[0].0.blend == Some(0.0));
        // moved without Ctrl it is set clear, and is a sphere of bricks again
        state.move_by([2, 0, 0], DVec3::ZERO);
        assert!(!state.joined() && state.ghosts().is_empty() && state.painted().iter().any(|b| b.2 == 0));
    }

    #[test]
    fn a_form_joined_half_a_microbrick_off_is_moved_onto_the_other_forms_cells() {
        let fresh = |state: &State| {
            let own: Vec<&[CellBrick]> = std::iter::once(&state.built).chain(state.others.iter().map(|o| &o.built)).map(|b| b.bricks.as_slice()).collect();
            state.painted().iter().filter(|b| b.0.mask != brickloft_core::shapes::CUBE && !own[b.2].contains(&b.0)).count()
        };
        let mut state = a_cube();
        state.add_form(Spec { form: Form::Sphere, points: vec![cell(0.0, 0.0, 0.0)], radius: 10.0, fill: true, ..Spec::default() });
        state.refresh(|| 0.0);
        let cube = state.others[0].place;
        let off = |state: &State| [0, 1, 2].map(|k| (state.place[k] - cube[k]).rem_euclid(2));
        // dragged with Ctrl to a place an odd unit off along x and z, it stops a unit short of the pointer on each
        state.stack = false;
        let to = [0, 1, 2].map(|k| cube[k] + [21, 8, 31][k] - state.place[k]);
        state.move_by(to, DVec3::ZERO);
        assert_eq!((off(&state), [0, 1, 2].map(|k| state.place[k] - cube[k])), ([0; 3], [21 - to[0].signum(), 8, 31 - to[2].signum()]));
        assert!(fresh(&state) > 20, "the join was not fitted afresh");
        // and goes on a whole microbrick at a time: one more unit moves nothing, two move two
        let at = state.place;
        state.move_by([1, 0, -1], DVec3::ZERO);
        assert_eq!(state.place, at);
        state.move_by([2, 0, -3], DVec3::ZERO);
        assert_eq!(state.place, [at[0] + 2, at[1], at[2] - 2]);
        state.stack = true;
        // set half off by other means (a save from before, or Claude), it is settled when next looked at, and that is said
        state.place[1] += 1;
        state.toast = None;
        state.refresh(|| 0.0);
        assert!(off(&state) == [0; 3] && state.toast.is_some() && fresh(&state) > 20);
        assert!(state.unblended().is_none());
    }

    #[test]
    fn a_workspace_opened_with_a_form_joined_half_a_microbrick_off_is_settled_the_first_time_it_is_built() {
        // the joined form is not the one being edited, and the one that is has not been built when the workspace is opened
        let cube = Spec { form: Form::Cube, points: vec![cell(0.0, 0.0, 8.0)], radius: 8.5, fill: true, ..Spec::default() };
        let ball = Spec { form: Form::Sphere, points: vec![cell(0.0, 0.0, 0.0)], radius: 10.0, fill: true, blend: Some(3.0), ..Spec::default() };
        let mut state = State::new();
        state.open(vec![(cube, Paint::default(), [0; 3]), (ball, Paint::default(), [9, 4, 31])]);
        state.refresh(|| 0.0);
        assert_eq!(state.others[0].place, [10, 4, 32], "the joined form was left half a microbrick off");
        let own = &state.others[0].built.bricks;
        assert!(state.painted().iter().filter(|b| b.2 == 1 && b.0.mask != brickloft_core::shapes::CUBE && !own.contains(&b.0)).count() > 20, "the join was not fitted afresh");
    }

    #[test]
    fn a_join_is_the_same_bricks_whichever_of_its_forms_is_being_edited() {
        let mut state = a_sphere_in_a_cube();
        state.spec.blend = Some(2.0);
        let before = bricks_where_they_stand(&state);
        state.activate(0);
        assert!(state.spec.form == Form::Cube && bricks_where_they_stand(&state) == before, "editing the cube changed the join");
        // and both of them joined, as when the cube is then moved with Ctrl too
        state.spec.blend = Some(0.0);
        let both = bricks_where_they_stand(&state);
        state.activate(0);
        assert!(bricks_where_they_stand(&state) == both, "with both forms joined, choosing the other to edit changed the join");
    }

    #[test]
    fn a_join_is_put_together_once_and_not_for_every_change_of_colour() {
        let mut state = a_sphere_in_a_cube();
        state.painted();
        let first = state.joins.borrow().as_ref().map(|j| j.1.clone()).unwrap();
        state.paint.colours = vec![[200, 30, 30, 255]];
        state.others[0].picked = true;
        let recoloured = state.painted();
        assert!(std::rc::Rc::ptr_eq(&first, &state.joins.borrow().as_ref().unwrap().1), "a change of colour put the join together again");
        assert!(recoloured.iter().any(|b| b.1 == Some([200, 30, 30, 255])));
        // moving a form, or changing its blend, does
        state.spec.blend = Some(1.0);
        state.painted();
        assert!(!std::rc::Rc::ptr_eq(&first, &state.joins.borrow().as_ref().unwrap().1));
    }

    #[test]
    fn stepping_stones_can_be_chosen_on_every_curve_as_it_starts() {
        // as the panel does it: the form as the editor starts it, then the pattern, then the colours
        for form in Menu::OFFERED.into_iter().filter(|form| form.curve()) {
            for (fill, busy) in [(false, false), (true, false), (false, true)] {
                let mut state = State::new();
                state.form = form;
                state.refresh(|| 0.0);
                state.spec.fill = fill;
                state.spec.stones = Some(brickloft_core::pattern::Stones { size: 10.0, gap: 1.5, uneven: 0.5, seed: 1 });
                state.paint = Paint { mode: crate::paint::Mode::Pattern, colours: crate::paint::palette("stepping stones").to_vec(), axis: 2, width: 2 };
                state.busy = busy;
                state.refresh(|| 0.0);
                let painted = state.painted();
                assert!(state.problem.is_some() || !painted.is_empty(), "{}: nothing laid", form.name());
            }
        }
    }

    #[test]
    fn a_cube_joined_to_a_cube_is_cut_into_a_few_blocks_and_not_into_cells() {
        let mut state = State::new();
        state.form = Menu::Cube;
        state.preset();
        state.refresh(|| 0.0);
        state.add_cube();
        state.refresh(|| 0.0);
        // moved a third of the way into the other, off its lines by an odd unit each way
        let towards = [0, 1, 2].map(|k| state.others[0].place[k] - state.place[k]);
        state.stack = false;
        state.move_by([towards[0] * 2 / 3 + 1, towards[1] * 2 / 3 + 1, 11], DVec3::ZERO);
        assert!(state.joined());
        // (a sharp crease: a rounded join is fitted afresh, and is cells and slopes, not blocks)
        state.spec.blend = Some(0.0);
        let all = state.painted();
        let mine: Vec<&Painted> = all.iter().filter(|b| b.2 == 0).collect();
        // what is left of a cube with a corner taken out is a handful of blocks, and most of the cube
        let cells: i32 = mine.iter().map(|b| b.0.ext.iter().product::<i32>()).sum();
        assert!(cells > 17 * 17 * 17 / 2 && cells < 17 * 17 * 17, "{cells} cells left");
        assert!(mine.len() <= 12, "{} bricks for a cube with a corner out", mine.len());
        assert!(mine.iter().any(|b| b.0.ext.iter().product::<i32>() > 500), "no large block is left");
        // no two bricks of the two cubes share room, and the other cube is whole
        let unit_box = |b: &Painted| ([0, 1, 2].map(|k| 2 * b.0.min[k] + b.3[k]), [0, 1, 2].map(|k| 2 * (b.0.min[k] + b.0.ext[k]) + b.3[k]));
        for (n, a) in all.iter().enumerate() {
            let a_box = unit_box(a);
            assert!(all[n + 1..].iter().all(|b| { let b_box = unit_box(b); (0..3).any(|k| a_box.1[k] <= b_box.0[k] || b_box.1[k] <= a_box.0[k]) }), "two bricks share room");
        }
        assert_eq!(all.iter().filter(|b| b.2 == 1).count(), 1);
    }

    #[test]
    fn a_form_far_from_another_is_not_compared_with_it_cell_by_cell() {
        // a cube beside a large sphere: the sphere's cells are never listed while the cube is resized clear of it
        let mut state = State::new();
        state.load_spec(Spec { form: Form::Sphere, points: vec![cell(0.0, 0.0, 30.0)], radius: 30.0, fill: true, ..Spec::default() });
        state.refresh(|| 0.0);
        let sphere = Standing::new(&state.built.bricks, state.place);
        let cube = [CellBrick { special: Special::NONE, mask: 0xff, min: [0, 0, 0], ext: [17, 17, 17] }];
        assert!(!sphere.meets(cells_of(&cube), [200, 0, 0]) && sphere.cells.get().is_none(), "the sphere's cells were listed for a cube nowhere near it");
        // touching its box is enough to look, and inside it they meet
        assert!(sphere.meets(cells_of(&cube), [0, 0, 40]) && sphere.cells.get().is_some());
    }

    #[test]
    fn a_path_of_stones_is_coloured_a_stone_at_a_time() {
        let mut state = State::new();
        state.spec = Spec { form: Form::Circle, points: vec![cell(0.0, 0.0, 0.0)], radius: 30.0, thick: 16.0, depth: 2, stones: Some(brickloft_core::pattern::Stones { size: 7.0, gap: 1.5, uneven: 0.5, seed: 2 }), ..Spec::default() };
        state.form = Menu::Circle;
        state.paint = Paint { mode: crate::paint::Mode::Pattern, colours: crate::paint::all_opaque(&crate::paint::STONE), axis: 2, width: 2 };
        state.refresh(|| 0.0);
        assert!(state.problem.is_none(), "{:?}", state.problem);
        let painted = state.painted();
        let pieces = brickloft_core::pattern::pieces(&state.built.bricks);
        // many stones, and every one of the colours in use
        let stones: std::collections::HashSet<u32> = pieces.iter().copied().collect();
        let colours: std::collections::HashSet<crate::paint::Rgba> = painted.iter().filter_map(|p| p.1).collect();
        assert!(stones.len() > 20 && colours.len() == 4, "{} stones in {} colours", stones.len(), colours.len());
        // the bricks of one stone are one colour
        let mut of_piece: std::collections::HashMap<u32, Option<crate::paint::Rgba>> = std::collections::HashMap::new();
        for (brick, piece) in painted.iter().zip(&pieces) {
            assert_eq!(*of_piece.entry(*piece).or_insert(brick.1), brick.1, "a stone is in two colours");
        }
    }

    #[test]
    fn a_pasted_form_joins_the_grid_being_worked_on() {
        let mut state = State::new();
        state.add_grid();
        let here = (state.spec.on_grid, state.spec.grid, state.spec.grid_at);
        // copied from some other grid, standing at some other angle
        let mut copied = state.full_spec();
        (copied.on_grid, copied.grid, copied.grid_at) = (7, [0.0, 0.0, 0.6, 0.8], [40.0, 0.0, 0.0]);
        let mut apart = copied.clone();
        apart.on_grid = 9;
        state.paste(vec![(copied.clone(), Paint::default(), [0; 3]), (copied, Paint::default(), [8, 0, 0]), (apart, Paint::default(), [16, 0, 0])]);
        // the last pasted is the one being edited: a grid of its own
        assert!(state.spec.on_grid != here.0, "a second grid in what was pasted joined the first");
        let joined = state.others.iter().filter(|o| (o.spec.on_grid, o.spec.grid, o.spec.grid_at) == here).count();
        // the form that was there, and the two pasted from one grid
        assert_eq!(joined, 3);
    }

    #[test]
    fn the_rings_and_arrows_turn_and_move_a_whole_grid() {
        let mut state = State::new(); // an arch across x, standing along z
        state.refresh(|| 0.0);
        // a second form on the same grid, and a third on a grid of its own
        state.add_form(state.full_spec());
        state.refresh(|| 0.0);
        state.add_grid();
        state.refresh(|| 0.0);
        assert_eq!(state.others.iter().map(|o| o.spec.on_grid).collect::<Vec<_>>(), vec![0, 0]);
        assert_eq!(state.spec.on_grid, 1);
        // Only what is picked is copied: the form being edited, and any picked with it.
        assert_eq!(state.copied().1.len(), 1);
        assert!(state.copied().0.iter().all(|b| b.2 == 0) && state.copied().0.len() == state.built.bricks.len());
        state.toggle_pick(1);
        let (bricks, forms) = state.copied();
        assert_eq!((forms.len(), forms[1].0.on_grid), (2, state.others[1].spec.on_grid));
        assert_eq!(bricks.iter().filter(|b| b.2 == 1).count(), state.others[1].built.bricks.len());
        assert!(bricks.iter().all(|b| b.2 < 2));
        state.toggle_pick(1);
        assert_eq!(state.copied().1.len(), 1);
        state.pick_all();
        assert_eq!(state.copied().1.len(), 3);
        // choosing another form to edit lets the rest go
        state.activate(0);
        assert_eq!(state.picked(), vec![true, false, false]);
        state.activate(0);
        state.refresh(|| 0.0);
        // (a copy is coloured as what it was copied from)
        state.paint.colours = vec![[10, 200, 30, 255]];
        state.add_copy();
        assert_eq!(state.paint.colours, vec![[10, 200, 30, 255]]);
        assert_eq!(state.others.last().unwrap().paint.colours, vec![[10, 200, 30, 255]]);
        state.remove_active();
        state.paint = Paint::default();
        state.refresh(|| 0.0);
        // back to the grid of two: its arrows and rings stand at the middle of both forms
        state.activate(0);
        state.refresh(|| 0.0);
        assert_eq!(state.spec.on_grid, 0);
        // (both picked: the arrows stand at the middle of what they move, and move the whole grid when that is all of it)
        state.others.iter_mut().filter(|o| o.spec.on_grid == 0).for_each(|o| o.picked = true);
        let (middle, reach) = state.gizmo().unwrap();
        let mate = state.others.iter().find(|o| o.spec.on_grid == 0).unwrap();
        let own = (state.bounds.unwrap(), state.place);
        let both_lo = (2 * own.0 .0[0] + own.1[0]).min(2 * mate.bounds.unwrap().0[0] + mate.place[0]) as f64 / 2.0;
        let both_hi = (2 * own.0 .1[0] + own.1[0]).max(2 * mate.bounds.unwrap().1[0] + mate.place[0]) as f64 / 2.0;
        assert!((middle.x - (both_lo + both_hi) / 2.0).abs() < 1e-9, "not at the middle of the two: {middle:?}");
        // a quarter of the way out to their furthest side, and the rings as large as the arrows
        assert!((reach[0] - GIZMO * (both_hi - both_lo) / 2.0).abs() < 1e-9 && state.rings().unwrap().1 == reach[0]);
        let bricks = state.built.bricks.clone();
        let foot = state.handles()[0].1;

        // the ring about y, seen along y: taken hold of and carried 37 degrees round
        let eye = middle - DVec3::Y * 200.0;
        let towards = |angle: f64| (middle + DVec3::new(angle.sin(), 0.0, angle.cos()) * 4.0 - eye).normalize();
        assert!(state.hold_ring(1, eye, towards(0.0)));
        state.drag(Handle::Spin(1), eye, towards(37f64.to_radians()), DVec3::Y);
        assert!(on_own_grid(&state.spec));
        let up = turned_way(state.spec.grid, DVec3::Z, false);
        assert!((up - DVec3::new(37f64.to_radians().sin(), 0.0, 37f64.to_radians().cos())).length() < 1e-9, "{up:?}");
        // both forms on the grid turned, and the one on the other grid did not
        let grids: Vec<(u32, bool)> = state.others.iter().map(|o| (o.spec.on_grid, on_own_grid(&o.spec))).collect();
        assert!(grids.contains(&(0, true)) && grids.contains(&(1, false)), "{grids:?}");
        // about the rings' middle, which has stayed where it was
        assert!((state.gizmo().unwrap().0 - middle).length() < 1e-9);
        // the same bricks, not fitted again, and the dots gone round with them
        assert!(!state.refresh(|| 0.0));
        assert_eq!(state.built.bricks, bricks);
        let now = state.handles()[0].1;
        assert!((now - (middle + turned_way(state.spec.grid, foot - middle, false))).length() < 1e-9);

        // a dot is dragged where it is seen: the crown, two cells further along the arch's own up
        let rise = state.arch_rise();
        let crown = state.handles().iter().find(|h| h.0 == Handle::Rise).unwrap().1;
        let side = turned_way(state.spec.grid, DVec3::Y, false);
        state.drag(Handle::Rise, crown + up * 2.0 - side * 80.0, side, side);
        assert!((state.arch_rise() - (rise + 2.0)).abs() <= 0.5, "rise {} from {rise}", state.arch_rise());
        state.spec.rise = Some(rise);
        state.refresh(|| 0.0);

        // an arrow moves the whole grid, freely, and nothing on it against anything else
        let (middle, _) = state.gizmo().unwrap();
        let places: Vec<[i32; 3]> = std::iter::once(state.place).chain(state.others.iter().map(|o| o.place)).collect();
        let far = middle + DVec3::new(-60.0, -200.0, 40.0);
        assert!(state.hold_arrow(2, far, (middle - far).normalize()));
        state.drag(Handle::Slide(2), far, (middle + DVec3::Z * 3.3 - far).normalize(), DVec3::Y);
        assert!((state.gizmo().unwrap().0 - (middle + DVec3::Z * 3.3)).length() < 1e-6, "{:?}", state.gizmo().unwrap().0 - middle);
        assert_eq!(std::iter::once(state.place).chain(state.others.iter().map(|o| o.place)).collect::<Vec<_>>(), places);
        // and a form is moved within its grid by its bricks: along the grid's own axes
        let at = state.handles()[0].1;
        state.take_hold(at);
        let along = turned_way(state.spec.grid, DVec3::X, false);
        state.lock = Lock::Axis(1);
        state.drag(Handle::Move, at + along * 2.0 - side * 80.0, side, side);
        assert_eq!([state.place[0] - places[0][0], state.place[1] - places[0][1], state.place[2] - places[0][2]], [4, 0, 0]);

        // levelled, the grid is the world's again, about where its middle was
        let middle = state.gizmo().unwrap().0;
        state.level();
        assert!(!on_own_grid(&state.spec) && state.others.iter().all(|o| !on_own_grid(&o.spec)));
        assert!((state.gizmo().unwrap().0 - middle).length() <= 0.9, "{:?}", state.gizmo().unwrap().0 - middle);
        // seen edge on, a ring cannot be taken hold of
        assert!(!state.hold_ring(1, middle - DVec3::X * 60.0, DVec3::X));
    }

    #[test]
    fn an_arrow_moves_the_forms_that_are_picked_and_leaves_the_rest_of_the_grid() {
        let mut state = State::new();
        state.form = Menu::Cube;
        state.preset();
        state.refresh(|| 0.0);
        state.add_cube();
        state.refresh(|| 0.0);
        state.add_cube();
        state.refresh(|| 0.0);
        assert!(state.others.iter().all(|o| o.spec.on_grid == state.spec.on_grid));
        let places = |state: &State| -> Vec<[i32; 3]> { std::iter::once(state.place).chain(state.others.iter().map(|o| o.place)).collect() };
        let pull = |state: &mut State, axis: usize, by: f64| {
            let (middle, _) = state.gizmo().unwrap();
            let far = middle + DVec3::new(-60.0, -200.0, 40.0);
            assert!(state.hold_arrow(axis, far, (middle - far).normalize()));
            let mut to = middle;
            to[axis] += by;
            state.drag(Handle::Slide(axis), far, (to - far).normalize(), DVec3::Y);
        };
        // nothing else picked: the form being edited goes up alone, and the arrows with it
        let (before, rings) = (places(&state), state.rings().unwrap().0);
        let arrows = state.gizmo().unwrap().0;
        pull(&mut state, 2, 5.0);
        let after = places(&state);
        assert_eq!(after[0], [before[0][0], before[0][1], before[0][2] + 10]);
        assert_eq!(after[1..], before[1..]);
        assert!((state.gizmo().unwrap().0 - (arrows + DVec3::Z * 5.0)).length() < 1e-9);
        // (the rings are at the middle of the whole grid, which is not where the arrows are)
        assert!((state.rings().unwrap().0 - state.gizmo().unwrap().0).length() > 1.0 && (state.rings().unwrap().0 - rings).length() < 6.0);
        // one picked with it: the two go together, and the third stays
        state.others[0].picked = true;
        pull(&mut state, 2, 3.0);
        let two = places(&state);
        assert_eq!((two[0][2] - after[0][2], two[1][2] - after[1][2], two[2]), (6, 6, after[2]));
        // moved down again beside the one that stays, and across at it with Ctrl held: it stops short of it
        state.others[0].picked = false;
        state.stack = true;
        pull(&mut state, 2, -8.0);
        let towards = [0, 1].map(|k| state.others[1].place[k] - state.place[k]);
        let axis = if towards[0].abs() > towards[1].abs() { 0 } else { 1 };
        let was = state.place[axis];
        pull(&mut state, axis, towards[axis] as f64 / 2.0);
        assert!(state.place[axis] != was && state.place[axis] != state.others[1].place[axis], "did not move towards it, or went into it: {:?}", places(&state));
        let all = state.painted();
        let unit_box = |b: &Painted| ([0, 1, 2].map(|k| 2 * b.0.min[k] + b.3[k]), [0, 1, 2].map(|k| 2 * (b.0.min[k] + b.0.ext[k]) + b.3[k]));
        for (n, a) in all.iter().enumerate() {
            let a_box = unit_box(a);
            assert!(all[n + 1..].iter().all(|b| { let b_box = unit_box(b); (0..3).any(|k| a_box.1[k] <= b_box.0[k] || b_box.1[k] <= a_box.0[k]) }), "two forms share room");
        }
        // all picked: the whole grid, as it always was
        state.others.iter_mut().for_each(|o| o.picked = true);
        let before = places(&state);
        pull(&mut state, 0, 4.0);
        assert!(places(&state).iter().zip(&before).all(|(now, was)| now[0] - was[0] == 8));
    }

    #[test]
    fn taking_a_change_back_builds_only_the_forms_it_changed() {
        let mut state = State::new();
        state.load_spec(Spec { form: Form::Sphere, points: vec![cell(0.0, 0.0, 12.0)], radius: 12.0, fill: true, ..Spec::default() });
        state.refresh(|| 0.0);
        state.record();
        state.add_cube();
        state.refresh(|| 0.0);
        state.record();
        // the cube is moved, and the move taken back: the sphere's bricks are the very ones it had
        let bricks = state.others[0].built.bricks.as_ptr();
        let was = state.place;
        state.stack = true;
        state.move_by([0, 0, 6], DVec3::ZERO);
        state.record();
        assert!(state.undo() && state.place == was);
        assert_eq!(state.others[0].built.bricks.as_ptr(), bricks, "the sphere was built again for a move of the cube");
        // and the cube's own, with nothing owed to be built
        assert!(!state.built.bricks.is_empty() && !state.refresh(|| 0.0));
        // a form that did change is built: the cube resized, and the resize taken back
        let size = state.built.bricks[0].ext;
        state.spec.radius += 4.0;
        state.refresh(|| 0.0);
        state.record();
        assert_ne!(state.built.bricks[0].ext, size);
        assert!(state.undo());
        state.refresh(|| 0.0);
        assert_eq!(state.built.bricks[0].ext, size);
        assert_eq!(state.others[0].built.bricks.as_ptr(), bricks);
    }

    #[test]
    fn taking_back_a_change_of_colour_builds_nothing_of_a_form_cut_out_of_another() {
        // (`restore` once kept a form's bricks under a key that did not strip
        // `carve`, which `rebuild` does: a carved form being edited was built
        // again after every undo, redo, open and change from MCP)
        let mut state = a_sphere_in_a_cube();
        state.spec.carve = true;
        state.refresh(|| 0.0);
        state.record();
        let bricks = state.built.bricks.as_ptr();
        state.paint.colours[0] = [10, 20, 30, 255];
        state.record();
        assert!(state.undo());
        assert!(!state.refresh(|| 0.0), "the carved form was built again for a change of colour taken back");
        assert_eq!(state.built.bricks.as_ptr(), bricks);
    }

    #[test]
    fn a_form_just_added_has_its_own_bricks_and_not_the_last_forms() {
        let mut state = State::new();
        state.load_spec(Spec { form: Form::Sphere, points: vec![cell(0.0, 0.0, 12.0)], radius: 12.0, fill: true, ..Spec::default() });
        state.refresh(|| 0.0);
        let sphere = state.built.bricks.len();
        assert!(sphere > 50);
        // (as a form slow to build would leave it: the next build would be made behind the window)
        state.build_ms = 1000.0;
        state.add_cube();
        // before anything is built again: one brick, the cube's, and the sphere set down whole beside it
        assert_eq!((state.built.bricks.len(), state.others[0].built.bricks.len()), (1, sphere));
        // and its first build is made at once, not behind the window
        state.refresh_behind(|| 0.0);
        assert!(!state.fitting() && state.built.bricks.len() == 1 && state.form == Menu::Cube);
    }

    #[test]
    fn joined_forms_are_drawn_apart_while_one_is_dragged_and_together_when_it_is_let_go() {
        let mut state = State::new();
        state.form = Menu::Cube;
        state.preset();
        state.refresh(|| 0.0);
        state.add_cube();
        state.refresh(|| 0.0);
        let towards = [0, 1, 2].map(|k| state.others[0].place[k] - state.place[k]);
        state.stack = false;
        state.move_by([towards[0] * 2 / 3, towards[1] * 2 / 3, 10], DVec3::ZERO);
        assert!(state.joined());
        let together = state.painted();
        assert!(together.len() > 2, "the two cubes were not cut into one build");
        // dragged: each its own one brick, and what is drawn of the one being edited does not change as it goes
        state.moving = true;
        assert_eq!(state.painted().len(), 2);
        let (own, rest) = state.drawn_from();
        state.move_by([2, 0, 0], DVec3::ZERO);
        assert!(state.drawn_from().0 == own && state.drawn_from().1 == rest);
        // let go: one build again
        state.moving = false;
        assert!(state.painted().len() > 2 && state.drawn_from().0 != own);
    }

    #[test]
    fn a_form_slow_to_build_is_built_on_another_thread_and_shown_when_it_is_done() {
        let wait = |state: &mut State| {
            for _ in 0..4000 {
                if state.refresh_behind(|| 0.0) {
                    return true;
                }
                std::thread::sleep(std::time::Duration::from_millis(5));
            }
            false
        };
        let mut state = State::new();
        state.form = Menu::Landscape;
        state.preset();
        state.refresh(|| 0.0);
        let flat = state.built.bricks.clone();
        // (as a lawn large enough to be slow would have it)
        state.build_ms = 1000.0;
        // a touch of the brush: nothing is built here, the lawn on screen is the one it was, and a build is under way
        state.spec.pulls.push((DVec3::new(4.0, 2.0, 2.0), DVec3::new(14.0, 0.0, 8.0)));
        assert!(!state.refresh_behind(|| 0.0) && state.fitting());
        assert_eq!(state.built.bricks, flat);
        // when it is done the lawn is the one a build here would have made
        let scene = state.scene;
        assert!(wait(&mut state) && !state.fitting() && state.scene > scene);
        let mut here = State::new();
        here.load_spec(state.full_spec());
        here.refresh(|| 0.0);
        assert!(state.built.bricks != flat && state.built.bricks == here.built.bricks);
        assert!(!state.refresh_behind(|| 0.0) && !state.fitting(), "built twice");
        // Another form chosen while a build is under way: the lawn is set
        // down among the others owed the bricks of what it now is, which
        // are built behind the window (where they were built here, with
        // the window held: see `catch_up`), and the build's answer is not
        // taken for the new form's.
        state.build_ms = 1000.0;
        state.spec.pulls.push((DVec3::new(-10.0, 0.0, 2.0), DVec3::new(10.0, 0.0, 6.0)));
        assert!(!state.refresh_behind(|| 0.0) && state.fitting());
        let mut touched = State::new();
        touched.load_spec(state.full_spec());
        touched.refresh(|| 0.0);
        state.add_cube();
        assert!(state.others[0].owed);
        wait_for_plants(&mut state);
        assert_eq!(state.others[0].built.bricks, touched.built.bricks, "the lawn was left with the bricks it had before its last touch");
        state.refresh(|| 0.0);
        let cube = state.built.bricks.clone();
        std::thread::sleep(std::time::Duration::from_millis(1500));
        state.refresh_behind(|| 0.0);
        assert!(state.form == Menu::Cube && state.built.bricks == cube);
    }

    #[test]
    fn a_plants_blend_and_stripes_run_up_it_however_it_is_turned_or_flipped() {
        for mode in [crate::paint::Mode::Blend, crate::paint::Mode::Stripes] {
            let plant = |turns: &[usize], flipped: bool| {
                let mut state = State::new();
                state.form = Menu::Plant;
                state.preset();
                state.usual_tree(brickloft_core::tree::Kind::Tulip);
                state.paint = Paint { mode, colours: vec![[200, 0, 0, 255], [0, 200, 0, 255], [0, 0, 200, 255]], axis: 2, width: 3 };
                turns.iter().for_each(|axis| state.turn(*axis, false));
                state.spec.flip[2] = flipped;
                state.refresh(|| 0.0);
                assert!(state.problem.is_none(), "{:?}", state.problem);
                // (each brick of a blend or stripes is cut where its colour changes, so the painted bricks are not the built ones one for one)
                let painted: Vec<(CellBrick, Option<crate::paint::Rgba>)> = state.painted().iter().map(|brick| (brick.0, brick.1)).collect();
                (painted, state.built.bricks.clone())
            };
            // how much of the plant is each colour, which turning or flipping it does not change
            let shares = |painted: &[(CellBrick, Option<crate::paint::Rgba>)]| {
                let mut shares: Vec<(Option<crate::paint::Rgba>, i64)> = Vec::new();
                for (brick, colour) in painted {
                    match shares.iter_mut().find(|(c, _)| c == colour) {
                        Some((_, room)) => *room += (brick.volume() * 8.0).round() as i64,
                        None => shares.push((*colour, (brick.volume() * 8.0).round() as i64)),
                    }
                }
                shares.sort();
                shares
            };
            // as it grew: the first colour at its foot, others above, and in a blend the last at its top (stripes come round again)
            let (upright, bricks) = plant(&[], false);
            let foot = upright.iter().min_by_key(|(b, _)| b.min[2]).unwrap().1;
            let top = upright.iter().max_by_key(|(b, _)| b.min[2] + b.ext[2]).unwrap().1;
            assert!(foot == Some([200, 0, 0, 255]) && (mode == crate::paint::Mode::Stripes || top == Some([0, 0, 200, 255])) && shares(&upright).len() >= 3, "{mode:?}: {foot:?} at its foot, {top:?} at its top");
            // Laid on its side about x, about y, both, upside down, and upside down on its side:
            // as much of each colour as upright (a build turned or flipped is the same bricks, cut at the same changes of colour).
            for (turns, flipped) in [(&[0usize][..], false), (&[1], false), (&[0, 1], false), (&[2, 0, 0], false), (&[], true), (&[1], true)] {
                let (painted, turned) = plant(turns, flipped);
                assert!(turned.len() == bricks.len() && (turns.is_empty() && !flipped || turned != bricks));
                assert_eq!(shares(&painted), shares(&upright), "{mode:?}, turned {turns:?}, flipped {flipped}: the colours are not where they were upright");
            }
        }
    }

    /// A lawn 180 by 120 with square corners, being edited.
    fn a_lawn() -> State {
        let mut state = State::new();
        state.form = Menu::Landscape;
        state.preset();
        let lawn = Spec { points: vec![cell(-90.0, -60.0, 0.0), cell(90.0, -60.0, 0.0), cell(90.0, 60.0, 0.0), cell(-90.0, 60.0, 0.0)], closed: true, protrude: true, radius: 4.0, ..state.full_spec() };
        state.load_spec(lawn);
        state.paint = Paint { mode: crate::paint::Mode::Pattern, colours: crate::paint::palette("grass").to_vec(), ..Paint::default() };
        state.refresh(|| 0.0);
        state
    }

    /// The user, 2026-11-19: a landscape is an area, starts rounded, and
    /// its dots are its real edge, foot of the slope included; the ground
    /// grown round it by digging is ground the brush shapes, where a click
    /// once made a dot that did nothing.
    #[test]
    fn a_landscapes_dots_are_its_edge_and_its_grown_ground_takes_the_brush() {
        use brickloft_core::grass::{DEPTH, USUAL_CURVY};
        let mut state = State::new();
        state.form = Menu::Landscape;
        state.preset();
        assert!(state.refresh(|| 0.0));
        let s = &state.spec;
        assert!(s.points.len() == 4 && s.closed && s.radius == 0.0 && s.grass.curvy == USUAL_CURVY && s.grass.depth == DEPTH.2, "{:?}", s.points);
        assert!(!state.dots().iter().any(|(h, _)| *h == Handle::Radius), "a reach dot on a landscape");
        let middle = s.points.iter().fold(DVec3::ZERO, |a, p| a + *p) / 4.0;
        let lawn = |state: &State| brickloft_core::spec::lawn_ground(&fitted(state.most_cells, &state.full_spec())).unwrap();
        // (each dot on the edge: its cell covered, or the cell in from it, which goes by its middle; and the cell a cell and a half on out from the corner not)
        let on_edge = |state: &State| {
            let g = lawn(state);
            let covered = |at: DVec3| g.at(at.x.floor() as i32, at.y.floor() as i32).is_some_and(|p| p.covered);
            state.dots().into_iter().filter(|(h, _)| matches!(h, Handle::Point(_))).all(|(_, at)| { let out = DVec3::new((at.x - middle.x).signum(), (at.y - middle.y).signum(), 0.0).normalize(); (covered(at) || covered(at - out)) && !covered(at + out * 1.5) })
        };
        // rounded, as it starts: the dots on its edge, inside its corners
        assert!(on_edge(&state) && (0..4).all(|i| (state.spec.points[i] + state.grown_out(i) - middle).truncate().length() < (state.spec.points[i] - middle).truncate().length() - 10.0));
        // square, and nothing dug: the dots on the points
        state.spec.grass.curvy = 0;
        assert!(state.refresh(|| 0.0));
        assert!((0..4).all(|i| state.grown_out(i) == DVec3::ZERO));
        // dug 12 in its middle: grown, and each dot that far out from its corner, outwards, on the edge
        state.spec.pulls.push((middle, DVec3::new(30.0, 0.0, -12.0)));
        assert!(state.refresh(|| 0.0));
        let grown = brickloft_core::spec::lawn(&fitted(state.most_cells, &state.full_spec())).unwrap().ground.grown();
        assert!(grown > 20.0 && on_edge(&state));
        for (i, (h, at)) in state.dots().into_iter().filter(|(h, _)| matches!(h, Handle::Point(_))).enumerate() {
            let point = state.spec.points[i];
            // (and down at the foot of the slope, as deep under the level as the deepest ground: the slope's run less its knee, see `brickloft_core::grass::banked`)
            let foot = grown * brickloft_core::grass::USUAL_SLOPE as f64 / 100.0 - 2.0;
            assert!(h == Handle::Point(i) && ((at - point).truncate().length() - grown).abs() <= 1.0 && (at - middle).truncate().length() > (point - middle).truncate().length() && foot >= 12.0 && (at.z - (point.z - foot)).abs() <= 1.0, "dot {i} at {at} for its point at {point}, grown {grown}");
        }
        // dragging a dot moves its point by as much, and the dot stays that far out
        let (before, shown) = (state.spec.points[0], state.dots().into_iter().find(|(h, _)| *h == Handle::Point(0)).unwrap().1);
        let to = shown + DVec3::new(-6.0, 0.0, 0.0);
        state.drag(Handle::Point(0), to + DVec3::Z * 50.0, -DVec3::Z, -DVec3::Z);
        assert!((state.spec.points[0].x - (before.x - 6.0)).abs() <= 1.0 && (state.spec.points[0].y - before.y).abs() <= 1.0, "the point went from {before} to {}", state.spec.points[0]);
        // Alt + click on the grown ground, past the dots' outline: a touch that digs it
        assert!(state.refresh(|| 0.0));
        let ring = state.spec.points[1] + (state.grown_out(1) * 0.5).truncate().extend(0.0);
        let (x, y) = (ring.x.floor() as i32, ring.y.floor() as i32);
        let was = lawn(&state).at(x, y).unwrap();
        assert!(was.covered, "the grown ground at {x}, {y} is no landscape");
        let handle = state.add_pull(ring + state.standing()).expect("no touch on the grown ground");
        assert_eq!(handle, Handle::Pull(1));
        // (dug 10 there: the bank holds the grown ground some 4 under the level, and the touch takes it under that)
        state.spec.pulls[1].1 = DVec3::new(8.0, 0.0, -10.0);
        assert!(state.refresh(|| 0.0));
        assert!(lawn(&state).at(x, y).unwrap().height < was.height - 2.0, "the touch did nothing to the grown ground");
        // and rounded again, grown: the dots still on the edge
        state.spec.grass.curvy = 60;
        assert!(state.refresh(|| 0.0) && on_edge(&state));
    }

    /// The user's rule, 2026-11-19: a setting that holds back what was
    /// asked says what was built and why. Dug deeper than Max depth, the
    /// ground stops at it, and the panel and MCP say so until the dig or
    /// the setting changes.
    #[test]
    fn a_dig_past_max_depth_is_said_and_not_silent() {
        let mut state = State::new();
        state.form = Menu::Landscape;
        state.preset();
        let middle = state.spec.points.iter().fold(DVec3::ZERO, |a, p| a + *p) / 4.0;
        state.spec.pulls.push((middle, DVec3::new(30.0, 0.0, -20.0)));
        assert!(state.refresh(|| 0.0) && state.depth_note().is_none());
        state.spec.pulls[0].1.z = -40.0;
        assert!(state.refresh(|| 0.0));
        let note = state.depth_note().expect("dug 40 with a Max depth of 24, and nothing said");
        assert!(note.contains("40") && note.contains("24"), "{note}");
        let told: serde_json::Value = serde_json::from_str(&crate::mcp::apply(&mut state, "get_workspace", &serde_json::json!({}), || 0.0).unwrap()).unwrap();
        assert_eq!(told["forms"][0]["depth_held_because"].as_str(), Some(note.as_str()));
        state.spec.grass.depth = 40;
        assert!(state.refresh(|| 0.0) && state.depth_note().is_none());
    }

    /// A new lawn is wide enough for a usual hill in its middle under the
    /// slope at its edge, and for a waterfall from Randomize: the user
    /// chose a wider new lawn once its edge sloped (2026-11-18), where the
    /// strip 40 across it was held no hill over 10 high at one in two.
    #[test]
    fn a_new_lawn_holds_a_usual_hill_in_its_middle_and_a_waterfall() {
        use brickloft_core::grass::USUAL_SLOPE;
        let mut state = State::new();
        state.form = Menu::Landscape;
        state.preset();
        assert!(state.refresh(|| 0.0) && state.problem.is_none());
        let (lo, hi) = state.bounds.unwrap();
        // (Its dots 158 by 106 apart, a tenth past the 144 by 96 it is to be
        // (the user, 2026-11-20). Rounded, as a new lawn starts since
        // 2026-11-19, the edge comes in from them, most at the corners and
        // 4 at the middles of its sides, see `brickloft_core::spec::rounded`:
        // about 144 by 96. Square, it is 158 by 106 from its outline to its
        // outline, which runs through the middles of cells: one cell more
        // each way of bricks.)
        assert!((140..=148).contains(&(hi[0] - lo[0])) && (92..=100).contains(&(hi[1] - lo[1])) && state.spec.grass.edge && state.spec.grass.slope == USUAL_SLOPE, "a new lawn from {lo:?} to {hi:?}");
        let mut square = State::new();
        square.form = Menu::Landscape;
        square.preset();
        square.spec.grass.curvy = 0;
        assert!(square.refresh(|| 0.0) && square.problem.is_none());
        let (lo, hi) = square.bounds.unwrap();
        assert_eq!((hi[0] - lo[0], hi[1] - lo[1]), (159, 107), "a new lawn made square from {lo:?} to {hi:?}");
        // a hill 20 high and 24 in range brushed in its middle is the hill the touch makes, every cell of it, with the slope at the edge on
        let middle = state.spec.points.iter().fold(DVec3::ZERO, |a, p| a + *p) / state.spec.points.len() as f64;
        // (smooth, to be compared with the touch's own height: a new lawn starts rough, see `brickloft_core::grass::roughened`)
        let mut hill = Spec { pulls: vec![(middle, DVec3::new(24.0, 0.0, 20.0))], ..state.full_spec() };
        assert_eq!(hill.grass.rough, brickloft_core::grass::USUAL_ROUGH);
        hill.grass.rough = 0;
        let ground = brickloft_core::spec::lawn_ground(&hill).unwrap();
        let (lo, hi) = ground.cells();
        let mut cells = 0;
        for (x, y) in (lo[1]..hi[1]).flat_map(|y| (lo[0]..hi[0]).map(move |x| (x, y))) {
            let raw = brickloft_core::spec::grass_ground(&hill, DVec3::new(x as f64 + 0.5, y as f64 + 0.5, middle.z));
            if raw >= 0.5 {
                cells += 1;
                // (to a hundredth: rounded, the lawn's sides are 4 nearer its middle, and the bank's ease into level ground, see `brickloft_core::grass::edged`, takes under a thousandth off the hill's top; the bricks go by whole cells)
                assert!((ground.at(x, y).unwrap().height - raw).abs() < 0.01, "the hill at {x}, {y}: {} where the touch makes {raw}", ground.at(x, y).unwrap().height);
            }
        }
        assert!(cells > 1000 && (ground.at(middle.x.floor() as i32, middle.y.floor() as i32).unwrap().height - 20.0).abs() < 0.01);
        // the strip a new lawn was, 100 by 40, flattens that hill to 10 and a little under
        // (open, as the strip was, with no Curviness, which only an area's edge has; built from the spec, the strip's reach is honoured as a save from before opens it, see `brickloft_core::spec::landscape_area`)
        let strip = Spec { radius: 20.0, closed: false, protrude: false, points: vec![middle - DVec3::X * 30.0, middle, middle + DVec3::X * 30.0], grass: brickloft_core::grass::Grass { curvy: 0, ..hill.grass }, ..hill.clone() };
        let top = brickloft_core::spec::lawn_ground(&strip).unwrap().at(middle.x.floor() as i32, middle.y.floor() as i32).unwrap().height;
        assert!(top <= 10.0, "the old strip held the hill at {top}");
        // and Randomize has room for its waterfall on it
        for seed in 1..=3 {
            let mut lawn = State::new();
            lawn.form = Menu::Landscape;
            lawn.preset();
            lawn.refresh(|| 0.0);
            assert!(lawn.randomize_lawn(seed, 0).unwrap().fall.is_some(), "seed {seed}: no waterfall on a new lawn");
        }
    }

    /// Wait for every form set down without bricks to be built behind the window, as the frames of a few seconds would.
    fn wait_for_plants(state: &mut State) {
        for _ in 0..6000 {
            state.build_owed();
            if state.owed() == 0 {
                return;
            }
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        panic!("{} plants were never built", state.owed());
    }

    #[test]
    fn the_landscapes_leaves_tick_is_every_plant_it_sets() {
        // (the user, 2026-11-19: one tick on the landscape for every plant it places, on to begin with)
        let mut state = a_lawn();
        assert!(state.spec.grass.soft);
        state.randomize_lawn(3, 60).unwrap();
        assert!(state.others.len() >= 8 && state.others.iter().all(|o| o.spec.tube), "a plant with solid leaves");
        // a plant the user changes is the user's, and keeps its own tick
        state.others[0].spec.tree.fullness += 1;
        state.spec.grass.soft = false;
        let changed = state.soften_plants();
        assert_eq!(changed, state.others.len() - 1);
        assert!(state.others[0].spec.tube && state.others[1..].iter().all(|o| !o.spec.tube));
        // and the rest are still Randomize's: the next press takes them away and sets solid ones in their place
        let lawn = state.place;
        assert!(state.others[1..].iter().all(|o| State::is_made(&o.spec, &o.paint, o.place, lawn)));
        let kept = state.others[0].spec.clone();
        state.randomize_lawn(4, 60).unwrap();
        assert!(state.others.iter().any(|o| o.spec == kept) && state.others.iter().filter(|o| o.spec != kept).all(|o| !o.spec.tube && State::is_made(&o.spec, &o.paint, o.place, lawn)));
    }

    #[test]
    fn randomize_makes_a_lawn_a_landscape_in_one_step_with_plants_built_behind_the_window() {
        use brickloft_core::tree::Kind;
        let mut state = a_lawn();
        state.record();
        let (flat, before) = (state.built.bricks.len(), state.forms());
        let at = std::time::Instant::now();
        let made = state.randomize_lawn(3, 60).unwrap();
        let took = at.elapsed();
        // the lawn: sculpted, with raised ponds and cliffs, built here and now, and a fall in it
        assert!(made.fall.is_some_and(|tall| tall >= 6) && made.ponds >= 2 && state.spec.pulls.len() == made.touches && state.spec.grass.raised && state.spec.grass.cliffs >= 2);
        assert!(state.built.bricks.len() != flat && state.built.shades.contains(&brickloft_core::grass::FOAM));
        // the plants: forms of their own on the lawn's grid, joined into it, with no bricks yet: nothing of theirs was built in the press
        assert!(made.plants.len() >= 8 && state.others.len() == made.plants.len() && state.owed() == made.plants.len(), "{} plants, {} forms, {} waiting", made.plants.len(), state.others.len(), state.owed());
        assert!(state.others.iter().all(|o| o.spec.form == Form::Tree && o.spec.blend == Some(0.0) && o.spec.on_grid == state.spec.on_grid && o.built.bricks.is_empty()));
        // of several kinds and sizes, each with its own seed, in colours of its kind's own
        let kinds: std::collections::HashSet<u8> = state.others.iter().map(|o| o.spec.tree.kind as u8).collect();
        let sizes: std::collections::HashSet<i64> = state.others.iter().map(|o| o.spec.rise.unwrap() as i64).collect();
        let seeds: std::collections::HashSet<u64> = state.others.iter().map(|o| o.spec.tree.seed).collect();
        assert!(kinds.len() >= 4 && sizes.len() >= 5 && seeds.len() == state.others.len());
        for other in &state.others {
            let name = brickloft_core::tree::KINDS[other.spec.tree.kind as usize].1;
            assert!(crate::paint::palettes(name).iter().any(|set| other.paint.colours == *set), "a {name} in colours that are no set of its kind's");
        }
        // built behind the window, one after another, each standing in the lawn's soil where the ground is
        let grown = std::time::Instant::now();
        wait_for_plants(&mut state);
        let grown = grown.elapsed();
        // The press is the lawn's own work, and no heavier than the plants
        // it leaves to be built after it. That a press builds no plant is
        // held above, by what it leaves (every plant owed, none with a
        // brick), which no load can change. The time is a check on the
        // press growing slow of itself, and is generous for that reason:
        // four times its plants. It was "less than its plants", and failed
        // under the load of the other tests at 721 ms against 703
        // (2026-11-19), since the press is one thread and the plants
        // several, and other tests take cores from one and not the other
        // alike; before that it was a fixed 1,500 ms, which failed the same
        // way (2026-11-18).
        assert!(took < grown * 4, "the press took {took:?}, and its plants {grown:?} after it");
        // (a troop of fungi is a few dozen bricks, any other plant more)
        let fungus = |o: &Item| o.spec.tree.kind.plant().category == brickloft_core::tree::Category::Fungi;
        assert!(state.others.iter().all(|o| !o.owed && o.built.bricks.len() > if fungus(o) { 0 } else { 50 } && o.bounds.is_some()));
        let ground = brickloft_core::spec::lawn_ground(&Spec { grid: LEVEL, grid_at: [0.0; 3], on_grid: 0, blend: None, ..state.full_spec() }).unwrap();
        for other in &state.others {
            let (x, y, z) = ((other.place[0] - state.place[0]) / 2, (other.place[1] - state.place[1]) / 2, (other.place[2] - state.place[2]) / 2);
            // (but a bracket fungus, which is up a tree's trunk: see `land::planting`)
            if other.spec.tree.kind == brickloft_core::tree::Kind::Bracket {
                continue;
            }
            let place = ground.at(x, y).unwrap();
            assert!(place.covered && place.water.is_none() && place.cliff == 0 && z == place.top - 1, "a plant at {x}, {y}, {z} on {place:?}");
        }
        // drawn as one build with the lawn: the grass gives way under each plant, and no two bricks share a cell
        state.refresh(|| 0.0);
        let painted = state.painted();
        let mut cells = std::collections::HashSet::new();
        for (brick, _, _, place) in &painted {
            for z in 0..brick.ext[2] { for y in 0..brick.ext[1] { for x in 0..brick.ext[0] {
                assert!(cells.insert([2 * (brick.min[0] + x) + place[0], 2 * (brick.min[1] + y) + place[1], 2 * (brick.min[2] + z) + place[2]]), "two bricks in one cell at {:?}", brick.min);
            } } }
        }
        // one step: Ctrl + Z puts back the flat lawn with no plants, and Ctrl + Y the landscape, with the bricks its plants had
        state.record();
        assert!(state.undo() && state.forms() == before && state.others.is_empty());
        // (a fungus as above: a bracket on a trunk is a few dozen bricks, as it was when it was built behind the window)
        assert!(state.redo() && state.others.len() == made.plants.len() && state.owed() == 0 && state.others.iter().all(|o| o.built.bricks.len() > if fungus(o) { 0 } else { 50 }), "made again, {} plants are waiting to be built over", state.owed());
        // The same seed is the same landscape, though the view has turned since: the fall faces the way it did for the first press
        let facing = state.spec.grass.facing;
        assert!(facing >= 0 && facing % 5 == 0, "a fall facing {facing}");
        state.camera_at.1 = [-state.camera_at.1[1], state.camera_at.1[0], state.camera_at.1[2]];
        // and the plants of the last are replaced: but for one the user moved, one the user changed, and one added by hand.
        let again = state.randomize_lawn(3, 60).unwrap();
        assert_eq!(state.spec.grass.facing, facing);
        assert_eq!((again.plants.clone(), again.replaced, state.others.len()), (made.plants.clone(), made.plants.len(), made.plants.len()));
        // (and none of them is built over: each is given the bricks its like had)
        state.record();
        state.others[0].place[0] += 4;
        state.others[1].spec.rise = Some(state.others[1].spec.rise.unwrap() + 6.0);
        let (moved, changed) = (state.others[0].place, state.others[1].spec.clone());
        let by_hand = Spec { points: vec![cell(0.0, 0.0, 0.0)], radius: 8.0, rise: Some(30.0), tree: brickloft_core::tree::Tree::of(Kind::Boxwood), ..state.others[2].spec.clone() };
        state.others.push(Item { spec: Spec { weights: Vec::new(), ..by_hand.clone() }, paint: Paint::default(), place: [state.place[0] + 300, state.place[1], state.place[2]], built: Built::default(), bounds: None, picked: false, owed: true });
        let next = state.randomize_lawn(4, 60).unwrap();
        assert_eq!(next.replaced, made.plants.len() - 2);
        assert!(state.others.iter().any(|o| o.place == moved) && state.others.iter().any(|o| o.spec == changed) && state.others.iter().any(|o| o.spec.weights.is_empty() && o.spec.tree.kind == Kind::Boxwood));
        assert_eq!(state.others.len(), next.plants.len() + 3);
        // through a save: the marks are part of the forms, so a landscape opened again is still known for what Randomize made
        let saved = crate::store::describe(&state.forms());
        let mut opened = State::new();
        opened.open(crate::store::forms_in(&saved).unwrap());
        assert!(opened.is_grass() && opened.owed() >= next.plants.len(), "the plants of a landscape opened from a save are built behind the window");
        // (and it knows how it was made: its foliage, which landscape, and the way its fall faces, saved with it)
        assert_eq!((opened.spec.grass.foliage, opened.spec.grass.landscape, opened.spec.grass.facing), (60, 4, facing));
        opened.build_owed_now();
        // (no plants: every group's density at 0, the trees' given with the press)
        (opened.spec.grass.bushes, opened.spec.grass.flowers, opened.spec.grass.fungi) = (0, 0, 0);
        let last = opened.randomize_lawn(5, 0).unwrap();
        assert_eq!((last.replaced, last.plants.len(), opened.others.len()), (next.plants.len(), 0, 3));
        // not for a form that is no lawn, nor a lawn turned on its side
        opened.activate(0);
        assert!(opened.randomize_lawn(1, 50).is_err());
        let mut turned = a_lawn();
        turned.turn(0, false);
        assert!(turned.randomize_lawn(1, 50).is_err());
    }

    /// Not a test: what a touch of the brush on a large lawn costs, and a tree joined into it.
    #[test]
    #[ignore]
    fn timing_sculpting_a_lawn() {
        use std::time::Instant;
        let mut state = State::new();
        state.form = Menu::Landscape;
        state.preset();
        state.spec.radius = 60.0;
        state.refresh(|| 0.0);
        println!("lawn: {} bricks, box {:?}", state.built.bricks.len(), state.bounds);
        let mut seed = 7u64;
        let mut next = || { seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407); ((seed >> 33) % 1000) as f64 / 1000.0 };
        for n in 0..24 {
            let at = DVec3::new(next() * 100.0 - 50.0, next() * 80.0 - 40.0, 2.0);
            state.spec.pulls.push((at, DVec3::new(10.0 + next() * 15.0, 0.0, next() * 12.0 - 4.0)));
            if n % 6 == 5 {
                state.busy = true;
                let t = Instant::now();
                state.refresh(|| 0.0);
                let dragging = t.elapsed();
                state.busy = false;
                let t = Instant::now();
                let again = state.refresh(|| 0.0);
                println!("{} touches: {} bricks; built while dragging {:?}; built again on letting go ({again}) {:?}", n + 1, state.built.bricks.len(), dragging, t.elapsed());
            }
        }
        let t = Instant::now();
        std::hint::black_box(state.painted().len());
        println!("painted, nothing joined: {:?}", t.elapsed());
        // an oak moved into it
        state.add_cube();
        state.form = Menu::Plant;
        state.preset();
        state.usual_tree(brickloft_core::tree::Kind::Oak);
        state.refresh(|| 0.0);
        let towards = [0, 1, 2].map(|k| state.others[0].place[k] - state.place[k]);
        state.stack = false;
        state.move_by([towards[0], towards[1], towards[2] + 4], DVec3::ZERO);
        println!("oak: {} bricks, joined {}", state.built.bricks.len(), state.joined());
        for n in 0..4 {
            let t = Instant::now();
            state.move_by([if n % 2 == 0 { 2 } else { -2 }, 0, 0], DVec3::ZERO);
            let moved = t.elapsed();
            let t = Instant::now();
            let all = state.painted().len();
            println!("oak moved a cell: move {:?}, painted {:?} ({all} bricks)", moved, t.elapsed());
        }
    }

    /// The view colours the form being edited a tile at a time, and only
    /// the tiles whose bricks as built changed (`tiles::Parts`, with
    /// `own_painter`). What it has after each change is what colouring the
    /// whole form gives: on a lawn of a pattern, touched again and again,
    /// and on a sphere in a blend, which is cut where its colour changes
    /// and whose box changes with its radius.
    #[test]
    fn colouring_a_tile_at_a_time_is_colouring_the_whole() {
        type Coloured = (CellBrick, Option<crate::paint::Rgba>);
        let sorted = |mut bricks: Vec<Coloured>| {
            bricks.sort_by_key(|(b, colour)| (b.min, b.ext, b.mask, b.special, *colour));
            bricks
        };
        // each change, then what the tiles have and how many of them were coloured again
        let check = |state: &mut State, changes: &[&dyn Fn(&mut State)]| {
            let (mut parts, mut by, mut coloured) = (crate::tiles::Parts::default(), None::<Painter>, std::collections::BTreeMap::new());
            let mut again = Vec::new();
            for change in changes {
                change(state);
                state.refresh(|| 0.0);
                let painter = state.own_painter().expect("a form drawn apart is coloured a tile at a time");
                let changed = parts.take(&state.built.bricks, &state.built.shades, by.as_ref() != Some(&painter));
                for key in &changed.gone {
                    coloured.remove(key);
                }
                for key in &changed.now {
                    let mut tile: Vec<Coloured> = Vec::new();
                    for (b, shade) in parts.of(key) {
                        painter.paint(b, *shade, |piece, colour| tile.push((piece, colour)));
                    }
                    coloured.insert(*key, tile);
                }
                by = Some(painter);
                let whole: Vec<Coloured> = state.painted().into_iter().filter(|b| b.2 == 0).map(|b| (b.0, b.1)).collect();
                assert!(sorted(coloured.values().flatten().copied().collect()) == sorted(whole), "after change {} of {}", again.len() + 1, changes.len());
                again.push((changed.now.len(), coloured.len()));
            }
            again
        };
        let mut lawn = State::new();
        lawn.form = Menu::Landscape;
        lawn.preset();
        lawn.spec.radius = 120.0;
        lawn.spec.points = vec![DVec3::new(-99.5, 0.5, 0.5), DVec3::new(0.5, 0.5, 0.5), DVec3::new(100.5, 0.5, 0.5)];
        let touch = |at: [f64; 2], amount: f64| move |state: &mut State| state.spec.pulls.push((DVec3::new(at[0], at[1], 0.5), DVec3::new(20.0, 0.0, amount)));
        let again = check(&mut lawn, &[&|_| {}, &touch([-150.5, 40.5], 7.0), &touch([90.5, -60.5], -5.0), &|state: &mut State| state.paint.colours[0] = [9, 9, 9, 255], &touch([-60.5, -30.5], 6.0)]);
        assert!(lawn.paint.mode == crate::paint::Mode::Pattern && lawn.built.bricks.len() > 6 * crate::tiles::EACH, "{} bricks", lawn.built.bricks.len());
        // (a touch colours the few tiles it reaches; a change of paint colours them all)
        assert!(again[1].0 <= 4 && again[2].0 <= 4 && again[3].0 == again[3].1 && again[4].0 <= 4, "tiles coloured again, of all: {again:?}");
        let mut ball = State::new();
        ball.form = Menu::Sphere;
        ball.preset();
        ball.paint = Paint { mode: crate::paint::Mode::Blend, colours: vec![[200, 30, 30, 255], [20, 40, 220, 255]], axis: 2, width: 3 };
        check(&mut ball, &[&|state: &mut State| state.spec.radius = 30.0, &|state: &mut State| state.spec.radius = 34.0, &|state: &mut State| state.paint.mode = crate::paint::Mode::Stripes]);
    }

    /// A frame with nothing new asks nothing of a lawn too large to be
    /// kept whole (`brickloft_core::grass::kept`). How far it grew and how
    /// deep it is dug (`note_reach`) were asked of the lawn at every such
    /// frame, and a lawn that large was laid out again to answer: 100 to
    /// 130 ms a frame for one 1000 cells by 800, measured in step 0
    /// (docs/performance.md), where it should be nothing.
    #[test]
    #[cfg(not(target_arch = "wasm32"))]
    fn a_frame_with_nothing_new_lays_no_large_lawn_out_again() {
        let mut state = State::new();
        state.form = Menu::Landscape;
        state.preset();
        // (a lawn of this size as the panel starts one is some 1.5 million bricks, over what is kept whole)
        let (w, h) = (1400.0, 1100.0);
        state.spec.points = vec![DVec3::new(-w / 2.0 + 0.5, -h / 2.0 + 0.5, 0.5), DVec3::new(w / 2.0 + 0.5, -h / 2.0 + 0.5, 0.5), DVec3::new(w / 2.0 + 0.5, h / 2.0 + 0.5, 0.5), DVec3::new(-w / 2.0 + 0.5, h / 2.0 + 0.5, 0.5)];
        state.refresh(|| 0.0);
        assert!(state.built.bricks.len() > 1_000_000 && state.reach.is_some(), "{} bricks", state.built.bricks.len());
        let at = std::time::Instant::now();
        for _ in 0..5 {
            assert!(!state.refresh_behind(|| 0.0));
        }
        // (laid out again, each is a lawn's build, a tenth of a second and more)
        assert!(at.elapsed() < std::time::Duration::from_millis(50), "five frames with nothing new took {:?}", at.elapsed());
    }

    /// Not a test: what a touch of the brush costs from the build to the
    /// tiles the graphics card is given, on lawns of three sizes, with the
    /// last build kept (`brickloft_core::grass`) and with nothing kept, as
    /// every touch was before. Run by name, with `--release -- --ignored --nocapture`.
    #[test]
    #[ignore]
    fn timing_a_touch_on_lawns_of_three_sizes() {
        use std::time::{Duration, Instant};
        for (name, long, wide) in [("180 by 120", 180.0, 120.0), ("300 by 240", 300.0, 240.0), ("600 by 480", 600.0, 480.0)] {
            let mut state = State::new();
            state.form = Menu::Landscape;
            state.preset();
            let (spread, half): (f64, f64) = (wide / 2.0, long / 2.0 - wide / 2.0);
            state.spec.radius = spread;
            state.spec.points = vec![DVec3::new(0.5 - half, 0.5, 0.5), DVec3::new(0.5, 0.5, 0.5), DVec3::new(0.5 + half, 0.5, 0.5)];
            let mut seed = 7u64;
            let mut next = || { seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407); ((seed >> 33) % 1000) as f64 / 1000.0 };
            state.spec.pulls = (0..24).map(|_| (DVec3::new((next() - 0.5) * (long - 20.0), (next() - 0.5) * (wide - 20.0), 2.0), DVec3::new(10.0 + next() * 15.0, 0.0, next() * 12.0 - 4.0))).collect();
            state.refresh(|| 0.0);
            let mut tiles = crate::tiles::Tiles::default();
            let mut take = |state: &State| {
                let at = Instant::now();
                let bricks = state.painted();
                let painted = at.elapsed();
                let at = Instant::now();
                let changed = tiles.take(bricks.iter().filter(|b| b.2 == 0).map(|(b, colour, ..)| (*b, { let [r, g, b, _] = colour.unwrap_or([0; 4]); [r, g, b] }, [false; 3])));
                let given: usize = changed.now.iter().map(|key| tiles.of(key).len()).sum();
                (painted, at.elapsed(), given, bricks.len())
            };
            take(&state);
            for kept in [true, false] {
                let mut least = [Duration::MAX; 3];
                let (mut given, mut all) = (0, 0);
                for n in 0..8 {
                    // a touch 20 in range made and taken back, turn about; with nothing kept, on a lawn of another seed each time, which is a lawn never built
                    if n % 2 == 0 { state.spec.pulls.push((DVec3::new(long / 4.0, wide / 5.0, 2.0), DVec3::new(20.0, 0.0, 7.0))); } else { state.spec.pulls.pop(); }
                    if !kept { state.spec.tree.seed += 1; }
                    state.busy = true;
                    let at = Instant::now();
                    state.refresh(|| 0.0);
                    let built = at.elapsed();
                    state.busy = false;
                    let (painted, taken, gave, of) = take(&state);
                    least = [least[0].min(built), least[1].min(painted), least[2].min(taken)];
                    // (with another seed every tile is other bricks: what is given then says nothing of a touch)
                    (given, all) = (gave, of);
                }
                println!("{name}, {}: build {:?}, bricks with their colours {:?}, finding the tiles that changed {:?}; {given} of {all} bricks to give the card", if kept { "the last build kept" } else { "nothing kept" }, least[0], least[1], least[2]);
            }
        }
    }

    /// Not a test: what moving and reshaping a form beside a large lawn
    /// costs, part by part. Run by name, with `--release -- --ignored --nocapture`.
    #[test]
    #[ignore]
    fn timing_a_cube_on_a_lawn() {
        use std::time::Instant;
        let mut state = State::new();
        state.form = Menu::Landscape;
        state.preset();
        state.spec.radius = 60.0;
        state.refresh(|| 0.0);
        println!("lawn: {} bricks, box {:?}", state.built.bricks.len(), state.bounds);
        state.add_cube();
        state.refresh(|| 0.0);
        // onto the lawn
        let towards = [0, 1, 2].map(|k| state.others[0].place[k] - state.place[k]);
        state.move_by([towards[0], towards[1], 40], DVec3::ZERO);
        println!("cube at {:?}, lawn at {:?}", state.place, state.others[0].place);
        let time = |what: &str, mut run: Box<dyn FnMut() + '_>| {
            let at = Instant::now();
            for _ in 0..20 {
                run();
            }
            println!("{what}: {:.2} ms each", at.elapsed().as_secs_f64() * 1000.0 / 20.0);
        };
        let mut n = 0;
        time("move the cube a unit", Box::new(|| { n += 1; state.move_by([if n % 2 == 0 { 1 } else { -1 }, 0, 0], DVec3::ZERO); }));
        time("painted", Box::new(|| { std::hint::black_box(state.painted().len()); }));
        time("join_where_touching", Box::new(|| state.join_where_touching([0; 3], false)));
        // down among the blades, inside the lawn's box
        state.stack = false;
        state.move_by([0, 0, -30], DVec3::ZERO);
        state.stack = true;
        state.spec.blend = None;
        println!("cube at {:?}", state.place);
        let mut n = 0;
        time("move the cube a unit, among the blades", Box::new(|| { n += 1; state.move_by([if n % 2 == 0 { 1 } else { -1 }, 0, 0], DVec3::ZERO); }));
        time("join_where_touching, among the blades", Box::new(|| state.join_where_touching([0; 3], false)));
        let mut n = 0;
        time("resize the cube and refresh", Box::new(|| { n += 1; state.spec.radius += if n % 2 == 0 { 1.0 } else { -1.0 }; state.refresh(|| 0.0); }));
        time("record a step to undo", Box::new(|| state.record()));
        state.activate(0);
        state.refresh(|| 0.0);
        let mut n = 0;
        time("move the lawn a unit", Box::new(|| { n += 1; state.move_by([if n % 2 == 0 { 1 } else { -1 }, 0, 0], DVec3::ZERO); }));
        time("join_where_touching from the lawn", Box::new(|| state.join_where_touching([0; 3], false)));
    }

    #[test]
    fn a_ring_is_on_the_grid_without_best_fit() {
        let misfit_at = |radius: f64| {
            let mut state = State::new();
            state.form = Menu::Circle;
            state.preset();
            state.spec.radius = radius;
            state.spec.thick = 2.0;
            (state.misfit().unwrap(), state)
        };
        let (half, mut state) = misfit_at(12.5);
        let (whole, _) = misfit_at(13.0);
        // (off the grid it was 14% and more)
        assert!(half < 0.1 && whole < 0.14, "radius 12.5 fits {half}, radius 13 fits {whole}");
        best_now(&mut state, None);
        assert!(state.misfit().unwrap() <= half);
    }

    /// A best-fit search from start to finish.
    fn best_now(state: &mut State, only: Option<Handle>) {
        state.snap_best(only);
        while state.search_step() {}
    }

    #[test]
    fn best_fit_is_done_a_little_at_a_time_and_says_how_far_it_has_got() {
        let mut state = State::new(); // an arch
        state.spec.rise = Some(10.5);
        let mut whole = State::new();
        whole.spec.rise = Some(10.5);
        best_now(&mut whole, None);
        assert!(!whole.searching() && !whole.best_note.is_empty());

        // a clock that says a build takes 10 ms, and frames of 15
        let clock = std::cell::Cell::new(0.0);
        let now = || {
            clock.set(clock.get() + 5.0);
            clock.get()
        };
        state.snap_best(None);
        assert_eq!(state.search_progress(), Some(0.0));
        // the frame it is begun in only shows the bar
        state.search_for(15.0, now);
        assert_eq!(state.search_progress(), Some(0.0));
        let (mut frames, mut last) = (0, 0.0);
        while state.searching() {
            state.search_for(15.0, now);
            if let Some(p) = state.search_progress() {
                assert!(p > last && p <= 1.0, "progress went from {last} to {p}");
                last = p;
            }
            frames += 1;
        }
        assert!(frames > 3, "the whole search was done in {frames} frames");
        // and it comes to what it came to done all at once
        assert_eq!((state.spec.clone(), state.best_note.clone()), (whole.spec.clone(), whole.best_note.clone()));

        // a change made by hand part way through ends it, and is kept
        state.spec.rise = Some(10.5);
        state.snap_best(None);
        state.search_for(15.0, now);
        state.search_for(15.0, now);
        assert!(state.searching());
        state.spec.thick += 1.0;
        let mine = state.spec.clone();
        state.search_for(15.0, now);
        assert!(!state.searching());
        assert_eq!(state.spec, mine);
    }

    #[test]
    fn best_fit_respects_the_drag_lock_and_the_handle_asked_for() {
        let mut state = State::new(); // an arch, with y held
        state.spec.rise = Some(10.5);
        let feet = state.spec.points.clone();
        best_now(&mut state, Some(Handle::Rise));
        assert_eq!(state.spec.points, feet, "only the rise was to change");
        assert_ne!(state.spec.rise, Some(10.5));
        best_now(&mut state, None);
        assert!(state.spec.points.iter().all(|p| p.y == 0.5), "y is locked");
    }

    #[test]
    fn a_saved_form_comes_back_as_it_was() {
        let mut state = State::new();
        state.form = Menu::Sphere;
        state.preset();
        state.cut = Cut::Dome;
        state.spec.radius = 11.0;
        let text = brickloft_core::report::spec_text(&state.full_spec());
        let mut other = State::new();
        other.load_spec(brickloft_core::report::parse_spec(&text).unwrap());
        assert_eq!((other.form, other.cut == Cut::Dome), (Menu::Sphere, true));
        assert_eq!(other.full_spec(), state.full_spec());

        let mut arch = State::new();
        arch.arch = 3;
        arch.spec.rise = Some(5.0);
        other.load_spec(brickloft_core::report::parse_spec(&brickloft_core::report::spec_text(&arch.full_spec())).unwrap());
        assert_eq!((other.form, other.arch), (Menu::Arch, 3));
        assert_eq!(other.full_spec(), arch.full_spec());
    }

    #[test]
    fn a_workspace_holds_several_forms_each_with_its_own_colours() {
        let mut state = State::new(); // an arch
        state.refresh(|| 0.0);
        let arch = state.full_spec();
        let arch_right = state.bounds.unwrap().1[0];
        state.paint.mode = crate::paint::Mode::Solid;
        state.paint.colours = vec![[10, 20, 30, 255]];

        // add a sphere: it becomes the form being edited, clear of the arch
        let mut sphere = State::new();
        sphere.form = Menu::Sphere;
        sphere.preset();
        state.add_form(sphere.full_spec());
        // (built once, as it was set down, and not again at the next frame)
        assert!(!state.refresh(|| 0.0), "built twice");
        assert_eq!((state.form, state.others.len()), (Menu::Sphere, 1));
        // (where it stands is in units, two to a cell)
        assert!(2 * state.bounds.unwrap().0[0] + state.place[0] >= 2 * (arch_right + 4), "the sphere overlaps the arch");
        assert_eq!(state.paint, Paint::default(), "a new form starts with its own colouring");

        // every brick is there, each with its own form's colour
        let all = state.painted();
        assert_eq!(all.len(), state.built.bricks.len() + state.others[0].built.bricks.len());
        assert!(all.iter().filter(|b| b.2 == 0).all(|b| b.1 == Some(Paint::default().colours[0])));
        assert!(all.iter().filter(|b| b.2 == 1).all(|b| b.1 == Some([10, 20, 30, 255])));

        // switch to the arch and back: nothing is rebuilt or lost
        let sphere_spec = state.full_spec();
        state.activate(0);
        assert_eq!(state.full_spec(), arch);
        assert_eq!(state.paint.colours, vec![[10, 20, 30, 255]]);
        assert!(!state.refresh(|| 0.0), "its bricks came with it");
        assert_eq!(state.others[0].spec, sphere_spec);

        // moving a form moves all of it, a unit (half a microbrick) at a time,
        // and changes nothing about it but where it stands
        assert!(state.handles().iter().all(|(h, _)| *h != Handle::Move), "a form has no dot to move it by");
        let bricks = state.built.bricks.clone();
        let at = state.spec.points[0] + DVec3::new(2.0, 0.0, 5.0);
        state.grab = Some(at);
        let eye = DVec3::new(0.0, -80.0, at.z);
        state.lock = Lock::Axis(1);
        state.drag(Handle::Move, eye, (at + DVec3::new(3.4, 0.0, 2.2) - eye).normalize(), DVec3::Y);
        assert_eq!(state.place, [7, 0, 4], "3.4 and 2.2 cells, to the nearest unit");
        assert_eq!(state.spec.points, arch.points);
        assert!(!state.refresh(|| 0.0), "a move is no reason to fit the form again");
        assert_eq!(state.built.bricks, bricks);
        // its dots, and its bricks as drawn and sent, are where it now stands
        assert_eq!(state.handles()[0].1, arch.points[0] + DVec3::new(3.5, 0.0, 2.0));
        assert!(state.painted().iter().filter(|b| b.2 == 0).all(|b| b.3 == [7, 0, 4]));
        // and a second, smaller pull carries on from where the first left it
        assert_eq!(state.grab, Some(at + DVec3::new(3.5, 0.0, 2.0)));

        // By an arrow it moves along that arrow's axis alone, whatever the
        // view and whatever is locked: here along y, which the lock holds.
        let (middle, reach) = state.gizmo().unwrap();
        assert!(reach.iter().all(|r| *r >= 1.5));
        let far = middle + DVec3::new(-60.0, -20.0, 40.0);
        let towards = |p: DVec3| (p - far).normalize();
        assert!(state.hold_arrow(1, far, towards(middle + DVec3::Y * 3.0)));
        let before = state.place;
        // the cursor wanders off the arrow as it goes: 2.3 cells along it, and well aside
        state.drag(Handle::Slide(1), far, towards(middle + DVec3::new(0.0, 5.3, 1.5)), DVec3::X);
        let went = [0, 1, 2].map(|k| state.place[k] - before[k]);
        assert!(went[0] == 0 && went[2] == 0 && (3..=6).contains(&went[1]), "went {went:?}");
        assert_eq!(state.gizmo().unwrap().0, middle + DVec3::Y * went[1] as f64 / 2.0);
        assert!(!state.refresh(|| 0.0) && state.built.bricks == bricks);
        // looking straight down an arrow, there is nowhere along it to take hold
        assert!(!state.hold_arrow(0, middle - DVec3::X * 50.0, DVec3::X));
        state.place = before;
        state.scene += 1;
        state.grab = Some(at + DVec3::new(3.5, 0.0, 2.0));

        // only a form with one size all round is resized by the wheel
        assert!(!state.resize(1.0), "an arch has no single size");
        // each of those changes can be taken back and made again
        state.record();
        let moved = state.place;
        state.spec.thick = 5.0;
        state.record();
        state.paint.colours = vec![[1, 2, 3, 255]];
        state.record();
        assert!(state.undo());
        assert_eq!((state.spec.thick, state.paint.colours.clone()), (5.0, vec![[10, 20, 30, 255]]));
        assert!(state.undo());
        assert_eq!((state.spec.thick, state.place, state.others.len()), (arch.thick, moved, 1));
        assert!(state.redo() && state.redo() && !state.redo());
        assert_eq!((state.spec.thick, state.paint.colours.clone()), (5.0, vec![[1, 2, 3, 255]]));
        // choosing the other form to edit is not a step, and a new change forgets what was undone
        assert!(state.undo());
        state.activate(0);
        state.record();
        state.activate(0);
        state.record();
        assert!(state.redo(), "choosing a form forgot what could be redone");
        assert!(state.undo());
        state.spec.thick = 7.0;
        state.record();
        assert!(!state.redo());
        assert!(state.undo() && state.undo());
        assert_eq!((state.spec.thick, state.place), (arch.thick, moved));
        // a move is a step of its own
        state.place[0] += 3;
        state.record();
        assert!(state.undo());
        assert_eq!(state.place, moved);
        state.refresh(|| 0.0);

        // dragged into the other form with Ctrl held, it stops against it or comes to rest on it
        state.refresh(|| 0.0);
        state.stack = true;
        let overlap = |state: &State| Standing::new(&state.others[0].built.bricks, state.others[0].place).meets(cells_of(&state.built.bricks), state.place);
        assert!(!overlap(&state));
        // where each begins and ends in units, and so how far apart their middles are
        let low = |b: Bounds, place: [i32; 3], k: usize| 2 * b.0[k] + place[k];
        let middle = |b: Bounds, place: [i32; 3], k: usize| b.0[k] + b.1[k] + place[k];
        let (other, theirs, mine, before) = (state.others[0].bounds.unwrap(), state.others[0].place, state.bounds.unwrap(), state.place);
        // straight at the middle of it (the drag is in the plane facing the eye, so not along y)
        let aim = [middle(other, theirs, 0) - middle(mine, before, 0), 0, low(other, theirs, 2) - low(mine, before, 2)];
        state.lock = Lock::Free;
        let at = state.handles()[0].1;
        state.grab = Some(at);
        let target = at + DVec3::new(aim[0] as f64, aim[1] as f64, aim[2] as f64) / 2.0;
        state.drag(Handle::Move, target + DVec3::new(0.0, -200.0, 0.0), DVec3::Y, DVec3::Y);
        assert_ne!(state.place, before, "it did not move at all");
        assert!(!overlap(&state), "the two forms overlap");
        // not where it was aimed, which is inside the other, but up or aside from there
        let went = [0, 1, 2].map(|k| state.place[k] - before[k]);
        let off: Vec<i32> = (0..3).map(|k| went[k] - aim[k]).filter(|d| *d != 0).collect();
        assert!(off.len() == 1 && (went[2] - aim[2]) >= 0, "aimed {aim:?}, went {went:?}");
        // resting on it or against it: one unit back the way it came would overlap
        let back = (0..3).find(|&k| went[k] != aim[k]).unwrap();
        state.place[back] -= (went[back] - aim[back]).signum();
        assert!(overlap(&state), "it stopped short of the other form");
        state.place = before;

        // removing the form being edited leaves the other; the last cannot go
        state.remove_active();
        assert_eq!((state.form, state.others.len()), (Menu::Sphere, 0));
        let before = state.spec.radius;
        assert!(state.resize(-1.0) && state.spec.radius == before - 1.0);
        assert!(state.resize(-1000.0) && state.spec.radius == 0.5);
        state.remove_active();
        assert_eq!(state.form, Menu::Sphere);
    }

    #[test]
    fn dragging_moves_handles_on_the_grid() {
        let mut state = State::new(); // an arch, locked to its upright plane
        let eye = DVec3::new(0.0, -50.0, 5.0);
        // drag the right foot (at 8.5, 0.5, 0.5) to a point 3.2 cells further
        // out and 1.7 up: (11.7, 0.5, 2.2), which is in the cell centred (11.5, 0.5, 2.5)
        let target = state.spec.points[1] + DVec3::new(3.2, 0.0, 1.7);
        state.drag(Handle::Point(1), eye, (target - eye).normalize(), DVec3::Y);
        assert_eq!(state.spec.points[1], DVec3::new(11.5, 0.5, 2.5), "whole cells, and y untouched");

        // pull the crown up: the rise becomes explicit, in whole units
        let crown = state.handles().iter().find(|(h, _)| *h == Handle::Rise).unwrap().1;
        let up = crown + DVec3::new(0.0, 0.0, 2.3);
        state.drag(Handle::Rise, eye, (up - eye).normalize(), DVec3::Y);
        let rise = state.spec.rise.unwrap();
        assert_eq!(rise, snap(rise));
        assert!(state.refresh(|| 0.0) && state.problem.is_none());

        // towards the horizon, and above it, the handle stays put
        let before = state.spec.points[1];
        // the handle moves in the plane y = 0.5, so a ray with almost no y
        // in it runs almost along that plane and meets it millions of cells away
        let level = DVec3::new(1.0, 1e-5, 0.3).normalize();
        state.drag(Handle::Point(1), eye, level, DVec3::Y);
        let skyward = DVec3::new(0.3, -0.2, 1.0).normalize(); // heading away from the plane: it never meets it
        state.drag(Handle::Point(1), eye, skyward, DVec3::Y);
        assert_eq!(state.spec.points[1], before);
        // and the most extreme drag that is allowed still builds
        state.drag(Handle::Point(1), eye, (DVec3::new(190.0, 0.5, 60.0) - eye).normalize(), DVec3::Y);
        assert!(state.spec.points[1].x > 100.0, "{}", state.spec.points[1]);
        assert!(state.refresh(|| 0.0) && state.problem.is_none(), "{:?}", state.problem);
        state.preset();

        // a sphere's radius handle
        state.form = Menu::Sphere;
        state.preset();
        let (_, at) = state.handles()[1];
        let out = at + DVec3::X * 3.4;
        state.drag(Handle::Radius, eye, (out - eye).normalize(), DVec3::Y);
        assert_eq!(state.spec.radius, 11.5);
    }
    /// A cube as the menu starts one, built.
    fn a_cube() -> State {
        let mut state = State::new();
        state.form = Menu::Cube;
        state.preset();
        state.refresh(|| 0.0);
        state
    }

    #[test]
    fn a_cube_starts_the_same_each_way_with_a_dot_on_every_side() {
        let state = a_cube();
        assert_eq!(state.full_spec().form, Form::Cube);
        // one brick, 17 each way, standing on the floor about the cell of its middle dot
        assert_eq!(state.bounds, Some(([-8, -8, 0], [9, 9, 17])));
        assert_eq!((state.built.bricks.len(), state.built.error), (1, 0.0));
        let dots = state.handles();
        assert_eq!(dots.iter().map(|d| d.0).collect::<Vec<_>>(), [Handle::Point(0)].into_iter().chain((0..6).map(Handle::Side)).collect::<Vec<_>>());
        // the middle dot in the middle, and each side's dot in the middle of that side of the brick
        assert_eq!(dots[0].1, DVec3::new(0.5, 0.5, 8.5));
        for side in 0..6 {
            let mut at = DVec3::new(0.5, 0.5, 8.5);
            at[side / 2] = [-8.0, 9.0, -8.0, 9.0, 0.0, 17.0][side];
            assert_eq!(dots[1 + side].1, at, "side {side}");
        }
    }

    #[test]
    fn dragging_a_side_of_a_cube_moves_that_side_and_no_other() {
        for side in 0..6 {
            let mut state = a_cube();
            state.place = [6, -4, 2]; // standing somewhere else, by whole and half microbricks
            let axis = side / 2;
            let outwards = if side % 2 == 0 { -1.0 } else { 1.0 };
            let (low, high) = state.bounds.unwrap();
            let at = state.handles().iter().find(|h| h.0 == Handle::Side(side)).unwrap().1;
            // looked at from square to the side's axis, the cursor 3.2 microbricks further out
            let mut way = DVec3::ZERO;
            way[axis] = outwards;
            let mut from = DVec3::ZERO;
            from[(axis + 1) % 3] = 1.0;
            state.drag(Handle::Side(side), at + way * 3.2 - from * 80.0, from, from);
            assert!(state.refresh(|| 0.0) && state.problem.is_none(), "side {side}: {:?}", state.problem);
            let (mut low_after, mut high_after) = (low, high);
            if side % 2 == 0 { low_after[axis] -= 3 } else { high_after[axis] += 3 };
            assert_eq!(state.bounds, Some((low_after, high_after)), "side {side}");
            assert_eq!((state.built.bricks.len(), state.built.error), (1, 0.0), "side {side}");
            // the dot is on the side it moved, and the next drag starts from there
            let now = state.handles().iter().find(|h| h.0 == Handle::Side(side)).unwrap().1;
            assert_eq!(now[axis], at[axis] + outwards * 3.0, "side {side}");
            // pushed in through the side opposite, it stops a microbrick short of it
            state.drag(Handle::Side(side), now - way * 60.0 - from * 80.0, from, from);
            state.refresh(|| 0.0);
            let (mut low_thin, mut high_thin) = (low, high);
            if side % 2 == 0 { low_thin[axis] = high[axis] - 1 } else { high_thin[axis] = low[axis] + 1 };
            assert_eq!(state.bounds, Some((low_thin, high_thin)), "side {side}");
        }
        // a cube turned a quarter turn is dragged as it is seen: the side that now faces up moves up
        // (where its bricks are in the workspace, in units: the cube is turned about its middle, which a side moves)
        let stands = |state: &State| {
            let (low, high) = state.bounds.unwrap();
            ([0, 1, 2].map(|k| 2 * low[k] + state.place[k]), [0, 1, 2].map(|k| 2 * high[k] + state.place[k]))
        };
        let mut state = a_cube();
        state.turn(0, false);
        state.refresh(|| 0.0);
        let (low, high) = stands(&state);
        let top = *state.handles().iter().filter(|h| matches!(h.0, Handle::Side(_))).max_by(|a, b| a.1.z.total_cmp(&b.1.z)).unwrap();
        state.drag(top.0, top.1 + DVec3::Z * 4.0 - DVec3::Y * 80.0, DVec3::Y, DVec3::Y);
        state.refresh(|| 0.0);
        assert_eq!(stands(&state), (low, [high[0], high[1], high[2] + 8]));
        // and its dot is still on the side it moved
        assert_eq!(state.handles().iter().find(|h| h.0 == top.0).unwrap().1, top.1 + DVec3::Z * 4.0);
    }


    /// A hanging basket's width and depth are set apart (the user,
    /// 2026-11-19): its dot along x moves its width alone and its dot along
    /// y its depth alone, the box staying on its point, and its bowl follows
    /// each; equal, the bowl is round.
    #[test]
    fn a_baskets_width_and_depth_are_dragged_apart() {
        use brickloft_core::tree::Kind;
        let mut state = State::new();
        state.form = Menu::Plant;
        state.preset();
        state.usual_tree(Kind::Basket);
        state.spec.radius = 10.0;
        state.spec.stretch.x = 1.0;
        state.refresh(|| 0.0);
        let dots: Vec<Handle> = state.handles().iter().map(|h| h.0).filter(|h| !matches!(h, Handle::Point(_) | Handle::Move | Handle::Slide(_) | Handle::Spin(_))).collect();
        assert_eq!(dots, [Handle::Rise, Handle::Side(1), Handle::Side(3)]);
        let span = |state: &State| { let (low, high) = state.bounds.unwrap(); [high[0] - low[0], high[1] - low[1]] };
        // (the bowl: its bricks a layer above its lowest, where nothing trails)
        let bowl = |state: &State| {
            let low = state.built.bricks.iter().zip(&state.built.shades).filter(|(_, s)| **s == brickloft_core::furniture::POT).map(|(b, _)| b.min[2]).min().unwrap();
            let at: Vec<&brickloft_core::shapes::CellBrick> = state.built.bricks.iter().zip(&state.built.shades).filter(|(b, s)| **s == brickloft_core::furniture::POT && b.min[2] <= low + 1 && b.min[2] + b.ext[2] > low + 1).map(|(b, _)| b).collect();
            [0, 1].map(|k| at.iter().map(|b| b.min[k] + b.ext[k]).max().unwrap() - at.iter().map(|b| b.min[k]).min().unwrap())
        };
        let (was, round) = (span(&state), bowl(&state));
        assert_eq!(round[0], round[1], "a square box's bowl is round");
        // wider along x alone
        let at = state.handles().iter().find(|h| h.0 == Handle::Side(1)).unwrap().1;
        state.drag(Handle::Side(1), at + DVec3::X * 6.0 - DVec3::Y * 80.0, DVec3::Y, DVec3::Y);
        state.refresh(|| 0.0);
        let (wider, oval) = (span(&state), bowl(&state));
        assert!(wider[0] > was[0] && wider[1] == was[1], "{was:?} to {wider:?}");
        assert!(oval[0] > round[0] && oval[1] == round[1], "the bowl {round:?} to {oval:?}");
        assert_eq!((state.spec.radius, 2.0 * state.spec.radius * state.spec.stretch.x), (10.0, 32.0));
        // deeper along y alone
        let at = state.handles().iter().find(|h| h.0 == Handle::Side(3)).unwrap().1;
        state.drag(Handle::Side(3), at + DVec3::Y * 4.0 - DVec3::X * 80.0, DVec3::X, DVec3::X);
        state.refresh(|| 0.0);
        let deeper = span(&state);
        assert!(deeper[1] > wider[1] && deeper[0] == wider[0], "{wider:?} to {deeper:?}");
        assert_eq!((state.spec.radius, 2.0 * state.spec.radius * state.spec.stretch.x), (14.0, 32.0));
    }
    #[test]
    fn a_cube_made_short_one_way_takes_a_pattern_on_its_broad_face() {
        // a wall: 2 through along x, by dragging its high x side in
        let mut state = a_cube();
        let at = state.handles().iter().find(|h| h.0 == Handle::Side(1)).unwrap().1;
        state.drag(Handle::Side(1), at - DVec3::X * 15.0 - DVec3::Y * 80.0, DVec3::Y, DVec3::Y);
        state.spec.mosaic = Some(brickloft_core::pattern::Mosaic { style: 0, size: 2, bevel: false, border: 1, seed: 1, mortar: true, sunk: false, stagger: -1, upright: false, uneven: [0; 2] });
        state.paint = Paint { mode: crate::paint::Mode::Pattern, colours: vec![[200, 200, 200, 255], [150, 30, 30, 255], [30, 30, 150, 255]], ..Paint::default() };
        assert!(state.refresh(|| 0.0) && state.problem.is_none(), "{:?}", state.problem);
        assert_eq!(state.bounds, Some(([-8, -8, 0], [-6, 9, 17])));
        // tiles, each right through the wall, in more than one colour
        assert_eq!(state.built.shades.len(), state.built.bricks.len());
        assert!(state.built.bricks.len() > 20 && state.built.bricks.iter().all(|b| (b.min[0], b.ext[0]) == (-8, 2)));
        let colours: std::collections::HashSet<_> = state.painted().iter().map(|b| b.1).collect();
        assert!(colours.len() > 1, "the pattern is one colour");
    }

    #[test]
    fn a_form_added_is_a_plain_cube_and_a_duplicate_is_a_copy() {
        let mut state = State::new();
        state.form = Menu::Sphere;
        state.preset();
        state.spec.max_ext = 40;
        state.paint = Paint { mode: crate::paint::Mode::Blend, colours: vec![[200, 30, 30, 255], [20, 40, 220, 255]], axis: 0, width: 3 };
        state.spec.on_grid = 3;
        state.spec.grid = [0.0, 0.0, 0.6, 0.8];
        state.refresh(|| 0.0);
        let (sphere, paint) = (state.full_spec(), state.paint.clone());
        // Duplicate: the same form in the same colours, on its grid
        state.add_copy();
        assert_eq!((state.full_spec(), state.paint.clone(), state.others.len()), (sphere.clone(), paint.clone(), 1));
        // Add to this grid: a cube as the menu starts one, plain, on the same grid at the same angle
        state.add_cube();
        state.refresh(|| 0.0);
        let cube = state.full_spec();
        assert_eq!((cube.form, cube.radius, cube.stretch, cube.fill, cube.points.clone()), (Form::Cube, 8.5, DVec3::ONE, true, vec![cell(0.0, 0.0, 8.0)]));
        assert_eq!((cube.on_grid, cube.grid), (3, [0.0, 0.0, 0.6, 0.8]));
        assert_eq!(cube.max_ext, 40, "how the build is fitted was not carried over");
        assert!(cube.cut.is_none() && state.paint == Paint::default() && state.form == Menu::Cube);
        assert_eq!((state.others.len(), state.built.bricks.len()), (2, 1));
        // set down clear of the forms already there
        assert!(state.others.iter().all(|o| o.place[0] < state.place[0]));
        // New grid: the same cube on a level grid of its own
        state.paint = paint;
        state.record();
        state.add_grid();
        let apart = state.full_spec();
        assert_eq!((apart.form, apart.on_grid, apart.grid, state.paint.clone()), (Form::Cube, 4, LEVEL, Paint::default()));
        assert_eq!(state.others.len(), 3);
        // one step to undo
        assert!(state.undo() && state.others.len() == 2 && state.spec.on_grid == 3);
    }

    /// A bookcase as the menu starts one, built.
    fn a_bookcase() -> State {
        let mut state = State::new();
        state.form = Menu::Furniture;
        state.preset();
        state.refresh(|| 0.0);
        state
    }

    /// How many shelves, bays and books the bookcase being edited has.
    fn counted(state: &State) -> (usize, usize, usize) {
        let spec = state.full_spec().snapped();
        let count = brickloft_core::furniture::Model::new(&spec.furniture, brickloft_core::spec::cube_sides(&spec, spec.points[0]), spec.max_ext, spec.wedges).unwrap().count;
        (count.shelves, count.bays, count.books)
    }

    #[test]
    fn furniture_starts_as_a_bookcase_on_the_floor_in_its_own_colours() {
        use brickloft_core::furniture::{Furniture, Kind};
        let mut state = a_bookcase();
        assert_eq!((state.full_spec().form, state.spec.furniture), (Form::Furniture, Furniture::of(Kind::Bookcase)));
        // 36 by 10 by 60, standing on the floor
        assert_eq!(state.bounds, Some(([-18, -5, 0], [18, 5, 60])));
        assert!(state.problem.is_none() && state.built.error == 0.0 && state.built.shades.len() == state.built.bricks.len());
        assert_eq!((state.paint.mode, state.paint.colours.as_slice()), (crate::paint::Mode::Pattern, crate::paint::palette("bookcase").as_slice()));
        // its bricks are in its colours: the wood, the back, and several of the books'
        let seen: std::collections::HashSet<crate::paint::Rgba> = state.painted().iter().filter_map(|b| b.1).collect();
        assert!(seen.len() >= 6 && seen.iter().all(|c| state.paint.colours.contains(c)), "{} colours", seen.len());
        // a dot at its middle and one on each side, as a cube has; no points are added to it, and nothing about it is searched for
        assert_eq!(state.handles().iter().map(|d| d.0).collect::<Vec<_>>(), [Handle::Point(0)].into_iter().chain((0..6).map(Handle::Side)).collect::<Vec<_>>());
        assert!(!state.can_pull() && state.add_pull(DVec3::new(0.5, -5.0, 30.0)).is_none() && state.tunable(None).is_empty());
        // every set of colours has a colour for each of its eight numbers, and a name
        let sets = crate::paint::palettes("bookcase");
        assert!(sets.len() == crate::paint::furniture_palette_names("bookcase").len() && sets.iter().all(|set| set.len() == crate::paint::USUAL_COLOURS));
        // put back to how it starts, it keeps its seed and the floor it stands on
        state.spec.furniture = Furniture { seed: 9, board: 5, books: 10, ..state.spec.furniture };
        state.spec.points[0].z += 20.0;
        state.usual_furniture(Kind::Bookcase);
        state.refresh(|| 0.0);
        assert_eq!((state.spec.furniture, state.bounds), (Furniture { seed: 9, ..Furniture::of(Kind::Bookcase) }, Some(([-18, -5, 20], [18, 5, 80]))));
        // and a save of it is read back as it was
        let forms = state.forms();
        assert_eq!(crate::store::forms_in(&crate::store::describe(&forms)).unwrap(), forms);
    }

    #[test]
    fn dragging_a_side_of_a_bookcase_resizes_it_and_its_shelves_and_books_follow() {
        // the cursor `far` microbricks further out than the dot on `side`, seen from square to the side's axis
        let dragged = |state: &mut State, side: usize, far: f64| {
            let axis = side / 2;
            let at = state.handles().iter().find(|h| h.0 == Handle::Side(side)).unwrap().1;
            let (mut way, mut from) = (DVec3::ZERO, DVec3::ZERO);
            (way[axis], from[(axis + 1) % 3]) = (if side % 2 == 0 { -1.0 } else { 1.0 }, 1.0);
            state.drag(Handle::Side(side), at + way * far - from * 80.0, from, from);
            assert!(state.refresh(|| 0.0) && state.problem.is_none(), "side {side}: {:?}", state.problem);
            assert!(state.built.error == 0.0 && state.built.shades.len() == state.built.bricks.len(), "side {side}");
        };
        let mut state = a_bookcase();
        state.place = [6, -4, 2];
        let (shelves, bays, books) = counted(&state);
        assert_eq!((shelves, bays), (3, 1));
        // its top dragged up by 26: the floor stays, and there are two more shelves, with books on them
        dragged(&mut state, 5, 26.2);
        assert_eq!(state.bounds, Some(([-18, -5, 0], [18, 5, 86])));
        let taller = counted(&state);
        assert!(taller.0 == shelves + 2 && taller.1 == 1 && taller.2 > books, "{taller:?}");
        // its right side dragged out by 40: the left stays, and it is two bays (70 inside, and a bay is 34 at most)
        dragged(&mut state, 1, 40.4);
        assert_eq!(state.bounds, Some(([-18, -5, 0], [58, 5, 86])));
        let wider = counted(&state);
        assert!(wider.0 == taller.0 && wider.1 == 2 && wider.2 * 2 > 3 * taller.2, "{wider:?} after {taller:?}");
        // its front dragged in by 4: shallower, and the same shelves and bays
        dragged(&mut state, 2, -4.0);
        assert_eq!(state.bounds, Some(([-18, -1, 0], [58, 5, 86])));
        assert_eq!((counted(&state).0, counted(&state).1), (wider.0, wider.1));
        // each side pushed in through the one opposite stops a microbrick short of it, and something is still built
        for side in [5, 1, 2] {
            dragged(&mut state, side, -500.0);
        }
        assert_eq!(state.bounds, Some(([-18, 4, 0], [-17, 5, 1])));
        assert_eq!(state.built.bricks.len(), 1);
        // and dragged back out it is a bookcase again
        for (side, far) in [(5, 59.0), (1, 35.0), (2, 9.0)] {
            dragged(&mut state, side, far);
        }
        assert_eq!(state.bounds, Some(([-18, -5, 0], [18, 5, 60])));
        assert_eq!(counted(&state), (shelves, bays, books));
        // undone, it is as it was before the last drag
        state.record();
        dragged(&mut state, 5, 30.0);
        assert!(state.undo() && state.refresh(|| 0.0));
        assert_eq!(state.bounds, Some(([-18, -5, 0], [18, 5, 60])));
    }

    #[test]
    fn a_piece_made_into_another_kind_keeps_its_seed_and_the_rest_are_made_to_match() {
        use brickloft_core::furniture::{Furniture, Kind};
        let mut state = a_bookcase();
        state.spec.furniture = Furniture { seed: 7, ..state.spec.furniture };
        // made a dining table: its usual size, on the floor it stood on, in the colours seed 7 picks, and still seed 7
        state.usual_furniture(Kind::Dining);
        state.refresh(|| 0.0);
        assert_eq!(state.spec.furniture, Furniture { seed: 7, ..Furniture::of(Kind::Dining) });
        assert_eq!(state.bounds, Some(([-22, -12, 0], [22, 12, 19])));
        let colours = crate::paint::furniture_paint(&state.spec.furniture);
        assert_eq!(state.paint.colours.as_slice(), colours);
        assert!(state.problem.is_none() && state.built.error == 0.0 && !state.can_pull());
        // its dots resize it as they do a cube, and it is a table at the new size
        let top = state.handles().iter().find(|h| h.0 == Handle::Side(5)).unwrap().1;
        state.drag(Handle::Side(5), top + DVec3::Z * 6.2 - DVec3::X * 80.0, DVec3::X, DVec3::X);
        state.refresh(|| 0.0);
        assert_eq!(state.bounds, Some(([-22, -12, 0], [22, 12, 25])));
        // two chairs of other seeds beside it, and a bookcase: matched, the chairs take the table's seed and colours, and the bookcase is left alone
        for (kind, seed) in [(Kind::Chair, 1), (Kind::Chair, 2), (Kind::Bookcase, 3)] {
            state.record();
            state.add_cube();
            state.form = Menu::Furniture;
            state.spec.furniture.seed = seed;
            state.usual_furniture(kind);
            state.refresh(|| 0.0);
        }
        let table = state.others.iter().position(|o| o.spec.furniture.kind == Kind::Dining).unwrap();
        state.activate(table);
        state.refresh(|| 0.0);
        assert_eq!(state.spec.furniture.kind, Kind::Dining);
        let before = state.forms();
        assert_eq!(state.match_furniture(), 2);
        let after = state.forms();
        for (n, ((spec, paint, _), (was, ..))) in after.iter().zip(&before).enumerate() {
            match spec.furniture.kind {
                Kind::Bookcase => assert_eq!(spec, was, "form {n}"),
                _ => assert_eq!((spec.furniture.seed, paint.colours.as_slice()), (7, colours.as_slice()), "form {n}"),
            }
        }
        // one step to undo, and nothing to do a second time
        assert_eq!(state.match_furniture(), 2);
        assert!(state.undo());
    }

    #[test]
    fn a_brick_of_a_colour_less_than_opaque_is_drawn_seen_through_at_its_step_of_glass() {
        let mut state = State::new();
        state.refresh(|| 0.0);
        let drawn = |state: &State| -> Vec<(Option<crate::paint::Rgba>, Option<crate::paint::Rgba>)> {
            let waters = state.waters();
            state.painted().iter().map(|b| (b.1, seen_through(&waters, b.1, b.2))).collect()
        };
        // opaque, as every form starts: nothing is seen through
        assert!(drawn(&state).iter().all(|(_, seen)| seen.is_none()));
        // one colour less than opaque: every brick, in its colour, as solid as its step of glass is drawn
        state.paint.colours = vec![[30, 60, 90, 120]];
        state.scene += 1;
        let all = drawn(&state);
        assert!(!all.is_empty() && all.iter().all(|(_, seen)| *seen == Some([30, 60, 90, crate::paint::drawn_alpha(120)])));
        // opaque red blended to clear blue: the bricks at the red end are solid and the rest seen through, ever clearer
        state.paint = Paint { mode: crate::paint::Mode::Blend, colours: vec![[200, 0, 0, 255], [0, 0, 200, 0]], axis: 0, width: 3 };
        state.scene += 1;
        let all = drawn(&state);
        assert!(all.iter().any(|(_, seen)| seen.is_none()) && all.iter().any(|(_, seen)| seen.is_some()));
        assert!(all.iter().all(|(colour, seen)| seen.is_some() == (colour.unwrap()[3] < 255)));
        let steps: std::collections::HashSet<u8> = all.iter().filter_map(|(_, seen)| seen.map(|c| c[3])).collect();
        assert!(steps.len() >= 3 && steps.iter().all(|a| (25..=225).contains(a)), "{steps:?}");
    }

    /// An oak, built, with its build noted as the frame loop notes it.
    fn an_oak() -> State {
        let mut state = State::new();
        state.form = Menu::Plant;
        state.preset();
        state.usual_tree(brickloft_core::tree::Kind::Oak);
        state.refresh(|| 0.0);
        state.record();
        state
    }

    #[test]
    fn cancelling_a_build_puts_the_form_back_as_its_bricks_show_it_and_leaves_no_step() {
        use crate::jobs::Cancel;
        let mut state = an_oak();
        let (before, bricks, paint, steps) = (state.full_spec(), state.built.bricks.clone(), state.paint.clone(), state.undone.len());
        // made twice the size, as a slow form: built behind the window, with a bar that can be cancelled
        state.build_ms = 1000.0;
        state.spec.radius *= 2.0;
        state.spec.rise = state.spec.rise.map(|r| r * 2.0);
        assert!(!state.refresh_behind(|| 0.0) && state.fitting());
        state.record();
        let jobs = state.jobs();
        assert_eq!(jobs.iter().map(|j| (j.name.as_str(), j.cancel)).collect::<Vec<_>>(), vec![("Building the oak", Some(Cancel::Build))]);
        state.cancel(Cancel::Build).unwrap();
        // as before the change: the form, its colours and its bricks, with nothing under way
        assert!(!state.fitting() && state.jobs().is_empty());
        assert!(state.full_spec() == before && state.paint == paint && state.built.bricks == bricks);
        // nothing is built again, and Ctrl + Z does not bring the cancelled change back
        assert!(!state.refresh_behind(|| 0.0) && !state.fitting() && state.built.bricks == bricks);
        state.record();
        assert_eq!(state.undone.len(), steps);
        // with nothing under way, there is nothing to cancel
        assert!(state.cancel(Cancel::Build).is_err());
    }

    #[test]
    fn a_form_over_the_limit_is_refused_and_said_once_in_a_popup_that_goes_to_the_setting() {
        // a sphere 17 across at single microbricks: some 5,000 cells
        let mut state = State::new();
        state.form = Menu::Sphere;
        state.preset();
        state.spec.grain = 1;
        assert!(state.refresh(|| 0.0) && state.problem.is_none());
        let bricks = state.built.bricks.clone();
        state.settle_failure();
        assert_eq!(state.failure, None, "a form that builds raises nothing");
        // a limit below it refuses it, and a change of the limit alone is enough to build again
        state.most_cells = 1000;
        assert!(state.refresh(|| 0.0));
        assert!(state.problem.is_some() && state.built.bricks == bricks, "{:?}", state.problem);
        state.settle_failure();
        let failure = state.failure.clone().expect("no popup");
        assert!(failure.settings && failure.title == "The sphere was not built", "{failure:?}");
        assert!(failure.why.contains("the most allowed in one form is 1,000") && failure.what_to_do.contains("Most cells in one form"), "{failure:?}");
        // dismissed, it is not raised again for the same failure
        state.failure = None;
        state.settle_failure();
        assert_eq!(state.failure, None);
        // nor while a slider is dragged through larger sizes, each another failure
        state.busy = true;
        for radius in [9.0, 10.0, 11.0] {
            state.spec.radius = radius;
            state.refresh(|| 0.0);
            state.settle_failure();
            assert_eq!(state.failure, None, "raised during the drag, at {radius}");
        }
        // once it ends and the form is built as it settles, it is said again: it has changed
        state.busy = false;
        state.refresh(|| 0.0);
        state.settle_failure();
        assert!(state.failure.as_ref().is_some_and(|f| f.why.contains("1,000")), "{:?}", state.failure);
        // raised again, the limit builds it, and the popup is not raised
        state.failure = None;
        state.most_cells = brickloft_core::spec::USUAL_MOST_CELLS;
        assert!(state.refresh(|| 0.0) && state.problem.is_none());
        state.settle_failure();
        assert_eq!(state.failure, None);
        // and a failure that is not a matter of the limit has no button to it
        let other = Failure::of(&state.full_spec(), Some(&BuildError::NeedsPoints { needs: 3, has: 1 }), "this form needs 3 points, and has 1", 1000);
        assert!(!other.settings && other.why == "This form needs 3 points, and has 1.", "{other:?}");
    }

    #[test]
    fn a_build_the_user_cancels_raises_no_popup() {
        let mut state = an_oak();
        state.build_ms = 1000.0;
        state.spec.rise = state.spec.rise.map(|r| r * 3.0);
        assert!(!state.refresh_behind(|| 0.0) && state.fitting());
        // (while it is being built, nothing is said)
        state.settle_failure();
        assert_eq!(state.failure, None);
        state.cancel(crate::jobs::Cancel::Build).unwrap();
        state.settle_failure();
        assert!(state.failure.is_none() && state.problem.is_none());
        // nor at the frames after, while the cancelled build winds down
        for _ in 0..3 {
            state.refresh_behind(|| 0.0);
            state.settle_failure();
            assert_eq!(state.failure, None);
        }
    }

    #[test]
    fn the_bricks_are_counted_by_shape_once_a_build_and_not_once_a_frame() {
        let mut state = an_oak();
        let line = state.brick_tally().to_string();
        assert!(line.starts_with(&format!("{} bricks: ", state.built.bricks.len())), "{line}");
        // The bricks are not counted again while they are the same build:
        // a brick changed behind the count's back is not seen. (Counted at
        // every frame, this would be another line.)
        let ramp = state.built.bricks.iter().position(|b| brickloft_core::shapes::shape_info(b.mask).is_some_and(|s| s.kind == brickloft_core::shapes::Kind::Ramp)).unwrap();
        state.built.bricks[ramp].mask = brickloft_core::shapes::CUBE;
        assert_eq!(state.brick_tally(), line);
        // another build is counted afresh
        state.spec.tree.seed += 1;
        assert!(state.refresh(|| 0.0));
        let count = state.built.bricks.len();
        assert!(state.brick_tally().starts_with(&format!("{count} bricks: ")));
        assert_ne!(state.brick_tally(), line);
    }

    #[test]
    fn a_change_made_while_a_build_runs_is_cancelled_with_it() {
        // Builds behind the window are overtaken by newer edits: the bricks
        // on screen are older than both changes, and Cancel takes both back.
        let mut state = an_oak();
        let (before, bricks) = (state.full_spec(), state.built.bricks.clone());
        state.build_ms = 1000.0;
        state.spec.radius *= 1.5;
        assert!(!state.refresh_behind(|| 0.0) && state.fitting());
        state.spec.tree.seed += 1;
        state.cancel(crate::jobs::Cancel::Build).unwrap();
        assert!(state.full_spec() == before && state.built.bricks == bricks && !state.fitting());
    }

    #[test]
    fn a_quick_form_made_slow_at_a_stroke_is_built_behind_the_window_with_a_bar() {
        // A sphere quick to build, given a size that is slow: built here,
        // it held the window with no bar. As the window has it, the build
        // is waited for no longer than `patience_ms` (none here, to stand
        // for a build that outlasts it) and then comes behind the window.
        let mut state = State::new();
        state.form = Menu::Sphere;
        state.preset();
        state.refresh(|| 0.0);
        // (as quick a build as a small sphere's is, whatever this machine's load made of it)
        state.build_ms = 0.0;
        let small = state.built.bricks.clone();
        state.patience_ms = 0.0;
        state.spec.radius = 60.0;
        assert!(!state.refresh_behind(|| 0.0) && state.fitting() && state.built.bricks == small);
        let jobs = state.jobs();
        assert_eq!(jobs.iter().map(|j| j.name.as_str()).collect::<Vec<_>>(), vec!["Building the sphere"]);
        for _ in 0..6000 {
            if state.refresh_behind(|| 0.0) {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        assert!(!state.fitting() && state.jobs().is_empty() && state.built.bricks != small);
        assert_eq!(state.built.bricks, build(&fitted(state.most_cells, &state.full_spec())).unwrap().bricks);
    }

    #[test]
    fn another_form_chosen_while_one_is_built_leaves_it_owed_its_bricks_and_not_built_here() {
        let mut state = an_oak();
        let old = state.built.bricks.clone();
        state.build_ms = 1000.0;
        state.spec.tree.seed += 1;
        assert!(!state.refresh_behind(|| 0.0) && state.fitting());
        state.add_cube();
        // set down with the bricks it had, and owed new ones, which come behind the window
        assert!(state.others[0].owed && state.others[0].built.bricks == old && !state.fitting());
        assert_eq!(state.jobs().len(), 0, "nothing is begun until the frame loop asks");
        state.build_owed();
        assert_eq!(state.jobs().iter().map(|j| j.name.as_str()).collect::<Vec<_>>(), vec!["Building the plants (1 of 1)"]);
        wait_for_plants(&mut state);
        let mut here = State::new();
        here.load_spec(state.others[0].spec.clone());
        here.refresh(|| 0.0);
        assert!(state.others[0].built.bricks == here.built.bricks && state.others[0].built.bricks != old);
    }

    #[test]
    fn cancelling_a_randomize_while_its_plants_are_built_takes_it_back() {
        use crate::jobs::Cancel;
        let mut state = a_lawn();
        state.record();
        let before = state.forms();
        let made = state.randomize_lawn(3, 60).unwrap();
        state.build_owed();
        state.record();
        let jobs = state.jobs();
        assert_eq!(jobs.len(), 1);
        assert_eq!((jobs[0].name.clone(), jobs[0].cancel), (format!("Building the plants (1 of {})", made.plants.len()), Some(Cancel::Plants)));
        state.cancel(Cancel::Plants).unwrap();
        assert!(state.forms() == before && state.owed() == 0 && state.jobs().is_empty());
        // and Ctrl + Y does not bring it back to be built over
        assert!(!state.redo());
        // A Randomize followed by another change is not taken back: Cancel
        // would take back the later change with it.
        state.randomize_lawn(4, 60).unwrap();
        state.build_owed();
        state.spec.grass.seed += 1;
        assert_eq!(state.jobs()[0].cancel, None);
        assert!(state.cancel(Cancel::Plants).is_err());
    }

    #[test]
    fn cancelling_a_search_for_the_best_fit_leaves_the_form_as_it_was() {
        let mut state = State::new();
        state.form = Menu::Arch;
        state.preset();
        state.refresh(|| 0.0);
        let before = state.full_spec();
        state.snap_best(None);
        // (the first frame waits, and the second tries a value)
        state.search_for(0.0, || 0.0);
        state.search_for(0.0, || 0.0);
        let jobs = state.jobs();
        assert_eq!(jobs.iter().map(|j| (j.name.as_str(), j.cancel)).collect::<Vec<_>>(), vec![("Finding the best fit", Some(crate::jobs::Cancel::Search))]);
        assert!(jobs[0].progress.fraction().is_some_and(|f| f > 0.0 && f < 1.0));
        state.cancel(crate::jobs::Cancel::Search).unwrap();
        assert!(!state.searching() && state.full_spec() == before && state.jobs().is_empty());
    }

    #[test]
    fn a_slow_join_is_drawn_apart_with_a_bar_until_it_comes_and_copied_whole() {
        let mut state = a_sphere_in_a_cube();
        state.spec.blend = Some(2.0);
        let joined = state.painted();
        let mut state = a_sphere_in_a_cube();
        state.spec.blend = Some(2.0);
        // as a join that outlasts the window's wait would be
        state.patience_ms = 0.0;
        let own = state.built.bricks.len() + state.others[0].built.bricks.len();
        let apart = state.painted();
        assert!(apart.len() == own && apart != joined, "drawn as the forms' own bricks while the join is put together");
        assert_eq!(state.jobs().iter().map(|j| (j.name.as_str(), j.cancel)).collect::<Vec<_>>(), vec![("Joining the forms", None)]);
        // the view is told when it has come, and draws it
        let scene = state.scene;
        for _ in 0..6000 {
            if state.poll_join() {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        assert!(state.scene > scene && state.jobs().is_empty());
        assert_eq!(state.painted(), joined);
        // what is copied or saved is joined, whatever the window's wait
        let mut copying = a_sphere_in_a_cube();
        copying.spec.blend = Some(2.0);
        copying.patience_ms = 0.0;
        assert_eq!(copying.painted_whole(), joined);
    }
}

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
