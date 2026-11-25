//! The Bricks form in the editor: placing bricks from the palette, picking
//! them, moving, resizing and turning them, all on the form's grid and none
//! into another brick on that grid (see `brickloft_core::bricks`).
//!
//! # Moving and resizing without modes
//!
//! A picked brick is moved by dragging it or one of its three arrows, and
//! resized by dragging a dot on one of its sides; the dots are always
//! there while one brick is picked. There were two modes, Move and Resize,
//! with a key each; the user asked for them to go (2026-11-18), since a
//! press on a dot, on an arrow and on the brick itself are three different
//! places and need no mode to tell them apart.
//!
//! A child of `state` so that it reaches the workspace's own fields; kept
//! apart because it is one feature, and `state.rs` is long enough.
//!
//! # Overlap
//!
//! Every change is tried on a copy of the bricks it moves and kept only if
//! none of them shares room with any brick in the way: the form's other
//! bricks, and the bricks of every other form on its grid, whatever they
//! are (the game refuses two bricks whose boxes overlap, on one grid).
//! Boxes are compared in game units, two to a cell, because a placed brick
//! stands on whole units and two forms may stand an odd unit apart. Boxes
//! that only touch do not meet. Forms are passed over by their bounds
//! first, so that a lawn of a hundred thousand bricks beside the bricks
//! costs one test of its box until a brick comes near it.
//!
//! # Units
//!
//! A placed brick stands on whole units, half a cell apart, and is moved a
//! unit at a time; its size stays in cells, in the steps the game resizes
//! its asset by. The user asked for it (2026-11-18): held to whole cells,
//! a brick one microbrick wide could not be centred on one two wide. Where
//! a dropped brick lands across the face it meets is in [`across`].

use super::{along_line, into_grid, on_own_grid, turned_way, Handle, Item, Menu, State};
use brickloft_core::bricks::{Brick, CATALOGUE};
use brickloft_core::spec::{Form, Spec};
use brickloft_core::DVec3;

/// The radius of a placed brick's side dots, in cells, on a brick large
/// enough to keep it: half that of the other dots, since on a brick 2
/// microbricks across six dots of the usual size hid the brick under them.
/// Smaller on a smaller face and larger on a larger one (see
/// [`State::face_dot`]); this is its size where nothing is picked.
pub const FACE_DOT: f64 = 0.35;

/// The largest a placed brick's side dot grows, as a radius in cells: on a
/// face 12 cells across or more. The user, 2026-11-19: "as the brick gets
/// larger, the blue control points for resize should also get larger,
/// relative to the brick size ... up to a maximum size". At an eighth of the
/// face a dot on a brick 40 across was 5 cells in radius and hid the face;
/// 1.5 is twice the other forms' dots (0.7), easy to find on a large brick
/// seen from afar, and on a 12-cell face still leaves its middle clear.
pub const MOST_FACE_DOT: f64 = 1.5;

/// A side of a brick being pulled by its dot: which brick and which
/// side, the brick as it was when the pull began and that side's middle
/// then, and the brick as the pull last left it.
///
/// The pull is measured from where it began, so that the size follows the
/// pointer and rounds to the same step on every frame. It belongs to one
/// side of one brick, as that brick was last left: a pull of one side once
/// carried on into the pull of another, starting it from the brick before
/// the first pull and from the first side's middle, so that resizing along
/// x and then along y put x back (the user, 2026-11-18). A pull of another
/// side, or of a brick changed since by anything else (an undo, a turn, a
/// move), begins afresh from the brick as it is.
#[derive(Clone, Copy, Debug)]
pub(super) struct Pull {
    brick: usize,
    side: usize,
    start: Brick,
    at: DVec3,
    left: Brick,
}

/// How far a placed or moved brick is looked for a free place from where it
/// was asked to go, in units: 64 cells.
const LOOK_FOR_ROOM: i32 = 128;

/// How near, in units, the middle a dropped brick would have under the
/// pointer must be to a middle that lines it up with the brick it lands on
/// for it to take that one instead (see [`across`]): a microbrick.
const PULL: f64 = 2.0;

/// A box in game units on one grid: its low corner and one past its high one.
type Units = ([i32; 3], [i32; 3]);

/// A fitted brick's box in units (its corner `min` and extent `ext` in
/// cells), in a form standing at `place` (units).
fn units(min: [i32; 3], ext: [i32; 3], place: [i32; 3]) -> Units {
    let lo = [0, 1, 2].map(|k| 2 * min[k] + place[k]);
    (lo, [0, 1, 2].map(|k| lo[k] + 2 * ext[k]))
}

/// A placed brick's box in units, in a form standing at `place` (units).
fn placed(b: &Brick, place: [i32; 3]) -> Units {
    let (lo, hi) = (b.low, b.high());
    ([0, 1, 2].map(|k| lo[k] + place[k]), [0, 1, 2].map(|k| hi[k] + place[k]))
}

/// How far either side of where the view's pick says a ray met a brick
/// [`met`] looks for the brick, in units: a cell and a half.
const PICK_SLACK: f64 = 3.0;

/// Which of `boxes` (each numbered, in units) a ray along `dir` first
/// enters near `at`, where the view's pick says it met a brick (units).
///
/// The pick reads where it met from a depth buffer, which at the distance
/// the view is usually at is out by a tenth of a cell or more: the point
/// it gives was often in front of the brick's face, outside its box, and
/// a press there picked no brick and moved none (the user, 2026-11-18,
/// after placing a second brick; in a hidden editor the points were 0.13
/// and 0.15 of a cell in front of the face). It was looked up a hair
/// along the ray from that point. So the ray is followed from a little in
/// front of it to a little past it, and the first box it enters there is
/// the brick; a brick dropped on another finds it the same way. Slab
/// test: https://en.wikipedia.org/wiki/Slab_method
fn met(boxes: impl Iterator<Item = (usize, Units)>, at: DVec3, dir: DVec3) -> Option<usize> {
    met_along(boxes, at, dir).map(|(n, _)| n)
}

/// [`met`], with how far along the ray the box is entered, in units from a
/// little in front of `at`: the same for any grid the ray is carried into,
/// a turn keeping lengths.
fn met_along(boxes: impl Iterator<Item = (usize, Units)>, at: DVec3, dir: DVec3) -> Option<(usize, f64)> {
    let dir = dir.normalize_or_zero();
    let from = at - dir * PICK_SLACK;
    boxes
        .filter_map(|(n, (lo, hi))| {
            let (mut near, mut far) = (f64::NEG_INFINITY, f64::INFINITY);
            for k in 0..3 {
                if dir[k].abs() < 1e-12 {
                    if from[k] < lo[k] as f64 || from[k] >= hi[k] as f64 {
                        return None;
                    }
                    continue;
                }
                let (a, b) = ((lo[k] as f64 - from[k]) / dir[k], (hi[k] as f64 - from[k]) / dir[k]);
                (near, far) = (near.max(a.min(b)), far.min(a.max(b)));
            }
            (near < far && far > 0.0 && near <= 2.0 * PICK_SLACK).then_some((n, near.max(0.0)))
        })
        .min_by(|a, b| a.1.total_cmp(&b.1))
}

/// Where along one axis across the face it lands on a dropped brick's low
/// corner goes, in units: `aim` is the point under the pointer, `ext` the
/// brick's extent in cells, and `under` the box of the brick it lands on
/// along that axis, if it lands on one.
///
/// Its middle goes to the unit nearest the pointer, so that it can stand
/// centred on a brick of either parity, unless a middle that lines it up
/// with the brick under it is within [`PULL`] of that: centred on it, or
/// flush with its low or its high side, the nearest of those (centred if
/// two are as near). Without the pull, centring a brick by hand on one a
/// stud wide would ask for the pointer within a quarter of a microbrick
/// of the middle; with it, anywhere within a microbrick will do. Further
/// out it lands where it is aimed, in half microbricks.
fn across(aim: f64, ext: i32, under: Option<(i32, i32)>) -> i32 {
    let free = aim.round() as i32 - ext;
    let Some((lo, hi)) = under else { return free };
    let off = |low: i32| (low as f64 + ext as f64 - aim).abs();
    // (a box's extent in units is even, so its middle is a whole unit)
    [(lo + hi) / 2 - ext, lo, hi - 2 * ext].into_iter().filter(|l| off(*l) <= PULL).min_by(|a, b| off(*a).total_cmp(&off(*b))).unwrap_or(free)
}

/// The steps, in units, that bricks are placed and moved in: a stud (10)
/// across and a plate (4) up where any of them is a studded brick, ramp or
/// corner, so that those keep to the stud grid as the game places them
/// (the user, 2026-11-20); a unit, half a microbrick, for any other.
pub(crate) fn grain(bricks: &[Brick]) -> [i32; 3] {
    let studded = bricks.iter().any(|b| matches!(b.asset().shape, brickloft_core::bricks::Shape::Special(p) if p.studded()));
    if studded { [2 * brickloft_core::studded::STUD, 2 * brickloft_core::studded::STUD, 2 * brickloft_core::studded::PLATE] } else { [1; 3] }
}

/// `v` units to the nearest whole number of steps of `step`.
fn to_step(v: i32, step: i32) -> i32 {
    (v as f64 / step as f64).round() as i32 * step
}

fn meet(a: &Units, b: &Units) -> bool {
    (0..3).all(|k| a.0[k] < b.1[k] && b.0[k] < a.1[k])
}

/// The box round some boxes.
fn around(boxes: &[Units]) -> Option<Units> {
    let first = *boxes.first()?;
    Some(boxes.iter().fold(first, |(lo, hi), (l, h)| ([0, 1, 2].map(|k| lo[k].min(l[k])), [0, 1, 2].map(|k| hi[k].max(h[k])))))
}

/// Which form a brick dropped from the palette goes into: the one being
/// edited, another already there (by its number among the others), or a
/// Bricks form made for it.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Goes {
    Edited,
    Other(usize),
    New,
}

/// Where a brick carried from the palette would land if let go of now.
/// Worked out as the pointer moves over the view, drawn there as the brick
/// itself, and placed as it is when let go, so that what is placed is what
/// was shown (the user asked to see the brick and not its icon,
/// 2026-11-18).
#[derive(Clone, PartialEq, Debug)]
pub struct Landing {
    pub asset: u16,
    /// the brick, in the cells of the form it goes into
    pub brick: Brick,
    pub into: Goes,
    /// the grid of that form (only `on_grid`, `grid` and `grid_at` are set)
    pub grid: Spec,
    /// where that form stands, in units: a new form stands at its grid's origin
    pub place: [i32; 3],
    /// whether there is room for it: if not, it is where it was asked to
    /// go, drawn as refused, and not placed
    pub room: bool,
}

impl State {
    /// Whether the form being edited is a Bricks form.
    pub fn is_bricks(&self) -> bool {
        self.form == Menu::Bricks
    }

    /// The bricks picked, by their number in the form, those still there.
    pub fn selection(&self) -> Vec<usize> {
        if !self.is_bricks() {
            return Vec::new();
        }
        self.selected.iter().copied().filter(|&n| n < self.spec.bricks.len()).collect()
    }

    /// A Bricks form as the menu starts one: one microbrick, to be added to
    /// from the palette.
    pub(super) fn usual_bricks(&mut self) {
        self.spec.points = super::usual_points(Menu::Bricks, 0.0).0;
        if self.spec.bricks.is_empty() {
            self.spec.bricks = std::sync::Arc::new(vec![Brick::new(0, [0, 0, 0], self.brick_colour)]);
        }
        (self.spec.blend, self.spec.carve, self.spec.turned, self.spec.flip, self.spec.mirror) = (None, false, brickloft_core::shapes::UPRIGHT, [false; 3], [false; 3]);
        self.selected.clear();
    }

    /// Every brick box in the way of bricks put into form `into`, standing
    /// at `place` on the grid of `grid`, in units, near `near`: every brick
    /// of every form on that grid but those of `into` numbered in `moving`.
    /// The form a brick goes into need not be the one being edited: a
    /// brick carried from the palette is tried where it would land before
    /// any form is switched to or made.
    fn in_the_way(&self, into: Goes, grid: &Spec, moving: &[usize], near: &Units) -> Vec<Units> {
        let on_it = |spec: &Spec| spec.on_grid == grid.on_grid || (!on_own_grid(spec) && !on_own_grid(grid));
        // (a Bricks form's own list, which a build behind the window may not have caught up with; any other form's bricks as built)
        let boxes = |is_bricks: bool, spec: &Spec, built: &super::Built, place: [i32; 3], skip: &[usize]| -> Vec<Units> {
            if is_bricks {
                spec.bricks.iter().enumerate().filter(|(n, _)| !skip.contains(n)).map(|(_, b)| placed(b, place)).filter(|u| meet(u, near)).collect()
            } else {
                built.bricks.iter().map(|b| units(b.min, b.ext, place)).filter(|u| meet(u, near)).collect()
            }
        };
        // (a Bricks form's bounds are of its bricks on the cells they are built on, and one a unit off them reaches a unit past)
        let near_box = |bounds: Option<([i32; 3], [i32; 3])>, place: [i32; 3]| bounds.is_some_and(|(lo, hi)| meet(&{ let (lo, hi) = units(lo, [0, 1, 2].map(|k| hi[k] - lo[k]), place); (lo, hi.map(|v| v + 1)) }, near));
        let mut taken = Vec::new();
        // the form being edited: always, if they go into it, since its bounds may not yet hold its newest bricks
        if into == Goes::Edited || (on_it(&self.spec) && near_box(self.bounds, self.place)) {
            taken.extend(boxes(self.is_bricks(), &self.spec, &self.built, self.place, if into == Goes::Edited { moving } else { &[] }));
        }
        for (k, other) in self.others.iter().enumerate().filter(|(_, o)| on_it(&o.spec)) {
            if into == Goes::Other(k) || near_box(other.bounds, other.place) {
                taken.extend(boxes(other.spec.form == Form::Bricks, &other.spec, &other.built, other.place, if into == Goes::Other(k) { moving } else { &[] }));
            }
        }
        taken
    }

    /// Whether `bricks`, standing in form `into` (at `place`, on the grid
    /// of `grid`) in place of those numbered `moving`, overlap nothing.
    fn fits(&self, into: Goes, grid: &Spec, place: [i32; 3], bricks: &[Brick], moving: &[usize]) -> bool {
        let boxes: Vec<Units> = bricks.iter().map(|b| placed(b, place)).collect();
        let Some(near) = around(&boxes) else { return true };
        let taken = self.in_the_way(into, grid, moving, &near);
        // (and not into each other: a turn or a paste of several may)
        let among = boxes.iter().enumerate().any(|(i, a)| boxes[i + 1..].iter().any(|b| meet(a, b)));
        !among && !boxes.iter().any(|b| taken.iter().any(|t| meet(b, t)))
    }

    /// Whether `bricks`, standing in the form being edited in place of
    /// those numbered `moving`, overlap nothing in their way.
    pub(super) fn bricks_fit(&self, bricks: &[Brick], moving: &[usize]) -> bool {
        self.fits(Goes::Edited, &self.spec, self.place, bricks, moving)
    }

    /// `bricks` moved by `by` units, or as near that as they fit: the
    /// nearest free place out along `out`, then up, then to the sides, as a
    /// form stacked with Ctrl comes to rest on top of or beside what is in
    /// its way. `None` if there is none within [`LOOK_FOR_ROOM`]. In form
    /// `into`, standing at `place` on the grid of `grid`.
    fn room_in(&self, into: Goes, grid: &Spec, place: [i32; 3], bricks: &[Brick], moving: &[usize], by: [i32; 3], out: [i32; 3]) -> Option<[i32; 3]> {
        let shifted = |shift: [i32; 3]| -> Vec<Brick> { bricks.iter().map(|b| Brick { low: [0, 1, 2].map(|k| b.low[k] + shift[k]), ..*b }).collect() };
        if self.fits(into, grid, place, &shifted(by), moving) {
            return Some(by);
        }
        // (in the bricks' own steps: a studded brick looks for room a stud or a plate away, and stays on the grid)
        let step = grain(bricks);
        let ways = [out, [0, 0, 1], [1, 0, 0], [-1, 0, 0], [0, 1, 0], [0, -1, 0]];
        for d in 1..=LOOK_FOR_ROOM {
            for way in ways.iter().filter(|w| **w != [0; 3]) {
                let shift = [0, 1, 2].map(|k| by[k] + way[k] * d * step[k]);
                if self.fits(into, grid, place, &shifted(shift), moving) {
                    return Some(shift);
                }
            }
        }
        None
    }

    /// [`State::room_in`] the form being edited.
    fn room_for(&self, bricks: &[Brick], moving: &[usize], by: [i32; 3], out: [i32; 3]) -> Option<[i32; 3]> {
        self.room_in(Goes::Edited, &self.spec, self.place, bricks, moving, by, out)
    }

    /// The brick of the form being edited at a point of the view that a
    /// ray along `dir` has just met: the first the ray enters near it (see
    /// [`met`]).
    pub fn brick_at(&self, at: DVec3, dir: DVec3) -> Option<usize> {
        // (in units, where the bricks stand, along the ray as the grid has it)
        let p = (into_grid(&self.spec, at) - self.standing()) * 2.0;
        met(self.spec.bricks.iter().map(|b| placed(b, [0; 3])).enumerate(), p, turned_way(self.spec.grid, dir, true))
    }

    /// The box, in units of a form standing at `place`, of the brick of
    /// form `form` (0 the form being edited) that a ray along `dir` has
    /// just met at `at`, on the grid `grid`: the brick a dropped brick
    /// lands on, which it may be lined up with (see [`across`]). Every
    /// brick of the form is looked at, which is a hundred thousand tests
    /// for a large lawn, a fraction of a millisecond, and only when the
    /// pointer moves.
    fn box_under(&self, form: usize, at: DVec3, dir: DVec3, grid: &Spec, place: [i32; 3]) -> Option<Units> {
        let (spec, built, theirs) = if form == 0 { (&self.spec, &*self.built, self.place) } else { self.others.get(form - 1).map(|o| (&o.spec, &*o.built, o.place))? };
        let (p, way) = (into_grid(grid, at) * 2.0, turned_way(grid.grid, dir, true));
        let off = [0, 1, 2].map(|k| theirs[k] - place[k]);
        let boxes: Vec<Units> = if spec.form == Form::Bricks { spec.bricks.iter().map(|b| placed(b, off)).collect() } else { built.bricks.iter().map(|b| units(b.min, b.ext, off)).collect() };
        // (where the form being dropped into stands, as the point is)
        let standing = boxes.iter().map(|(lo, hi)| ([0, 1, 2].map(|k| lo[k] + place[k]), [0, 1, 2].map(|k| hi[k] + place[k]))).enumerate();
        met(standing, p, way).map(|n| boxes[n])
    }

    /// The colour of the brick of form `form` (0 the form being edited)
    /// that a ray along `dir` has just met at `at`, as it is coloured: for
    /// the eyedropper (see `eyedropper`). Of the form's own bricks, as its
    /// paint colours them, and not of a join's, which take those colours.
    /// `None` for no brick there, or one left to the player's colour.
    pub fn colour_at(&self, form: usize, at: DVec3, dir: DVec3) -> Option<crate::paint::Rgba> {
        let full = self.full_spec();
        let (spec, built, paint, bounds, place) = if form == 0 { (&full, &*self.built, &self.paint, self.bounds, self.place) } else { self.others.get(form - 1).map(|o| (&o.spec, &*o.built, &o.paint, o.bounds, o.place))? };
        let (p, way) = (into_grid(spec, at) * 2.0, turned_way(spec.grid, dir, true));
        if spec.form == Form::Bricks {
            let n = met(spec.bricks.iter().map(|b| placed(b, place)).enumerate(), p, way)?;
            return Some(spec.bricks[n].colour);
        }
        let own = met_along(built.bricks.iter().map(|b| units(b.min, b.ext, place)).enumerate(), p, way);
        // A brick of a part on a grid of its own (a curved wall's segment,
        // see `brickloft_core::curved`), which a pick of it gives as its
        // form's: the ray carried into each part's grid, and the nearest
        // brick it meets there, if nearer than any of the form's own.
        let theirs = (!built.turned.is_empty()).then(|| {
            let offset = DVec3::from_array(place.map(f64::from));
            self.turned_painted()
                .into_iter()
                .filter(|part| part.form == form)
                .filter_map(|part| {
                    let back = brickloft_core::DMat3::from_cols_array_2d(&part.turn).transpose();
                    let local = back * ((p - offset) / 2.0 - DVec3::from_array(part.at)) * 2.0;
                    let (n, near) = met_along(part.bricks.iter().map(|(b, _)| units(b.min, b.ext, [0; 3])).enumerate(), local, back * way)?;
                    Some((near, part.bricks[n].1))
                })
                .min_by(|a, b| a.0.total_cmp(&b.0))
        });
        match (own, theirs.flatten()) {
            (Some((_, near)), Some((there, colour))) if there < near => colour,
            (Some((n, _)), _) => super::painting::colour_of((built, paint, bounds, place, spec), Some(n), &built.bricks[n]),
            (None, Some((_, colour))) => colour,
            (None, None) => None,
        }
    }

    /// A click on the form being edited, a Bricks form, at `at` along a ray
    /// in direction `dir`: picks the brick there, alone or with Shift added
    /// to the bricks picked (or let go if it was). Returns whether a brick
    /// was there, and whether it is picked now.
    pub fn click_brick(&mut self, at: DVec3, dir: DVec3, shift: bool) -> Option<bool> {
        let n = self.brick_at(at, dir)?;
        self.selected.retain(|&s| s < self.spec.bricks.len());
        let picked = if shift {
            match self.selected.iter().position(|&s| s == n) {
                Some(i) => {
                    self.selected.remove(i);
                    false
                }
                None => {
                    self.selected.push(n);
                    true
                }
            }
        } else {
            // a press on a brick already picked keeps the others, to be moved with it
            if !self.selected.contains(&n) {
                self.selected = vec![n];
            }
            // (the last one picked is the one resized: see `brick_sides`)
            self.selected.retain(|&s| s != n);
            self.selected.push(n);
            true
        };
        self.grab = Some(into_grid(&self.spec, at));
        self.resize_from = None;
        self.scene += 1;
        Some(picked)
    }

    /// The height of the floor drawn under everything, in cells: under the
    /// lowest brick of any form, less the gap asked for. A brick dropped
    /// where the ray meets no brick lands on it.
    pub fn floor(&self) -> f64 {
        // (as the view draws it, an arch's legs among what holds it: see `floor::drawn`)
        let edited = self.full_spec();
        let forms: Vec<crate::floor::Placed> = self.others.iter().map(|i| (&i.spec, i.place, i.bounds)).chain([(&edited, self.place, self.bounds)]).collect();
        crate::floor::drawn(&forms, self.floor_gap) as f64
    }

    /// Where a brick of `asset` dropped from the palette would land, at a
    /// pixel whose ray runs from `origin` along `dir`: `hit` is where it
    /// met a brick and which form's (0 the form being edited), and `floor`
    /// the height of the floor drawn under everything, which it lands on if
    /// it met nothing. Nothing is changed: the brick is tried where it
    /// would go before any form is switched to or made, so that it can be
    /// shown there while it is carried (see [`Landing`]).
    ///
    /// It goes into the form being edited if that is a Bricks form on the
    /// grid it lands on; else into a Bricks form already on that grid (the
    /// one it landed on, if it is one); else a new Bricks form is to be
    /// made on that grid. Fewer forms each holding more bricks: a brick
    /// dropped beside another is one form with it, and the forms list does
    /// not grow by one for every brick. Against the face it landed on, and
    /// across it where [`across`] says, or as near as there is room. An
    /// error says why it cannot land at all.
    pub fn landing(&self, asset: u16, origin: DVec3, dir: DVec3, hit: Option<(DVec3, usize)>, floor: f64) -> Result<Landing, String> {
        self.landing_sized(asset, None, origin, dir, hit, floor)
    }

    /// [`State::landing`] for a brick of `asset` at `size` in its own frame,
    /// or its usual size: the palette offers the studded brick as a 1x1
    /// plate and as a 1x1 brick.
    ///
    /// A studded brick lands on the stud grid: across the face it lands
    /// on, its low corner is at a whole number of studs from the world's
    /// origin (where the form stands counted in), as the game places one,
    /// so that its studs line up with every other studded brick's.
    pub fn landing_sized(&self, asset: u16, size: Option<[i32; 3]>, origin: DVec3, dir: DVec3, hit: Option<(DVec3, usize)>, floor: f64) -> Result<Landing, String> {
        let Some(entry) = CATALOGUE.get(asset as usize) else {
            return Err("No such brick.".into());
        };
        if let Some(Err(why)) = size.map(|s| entry.check(s)) {
            return Err(format!("{why}."));
        }
        // the grid it lands on: that of the form it landed on, or the world's
        let landed: Option<&Spec> = hit.and_then(|(_, form)| if form == 0 { Some(&self.spec) } else { self.others.get(form - 1).map(|o| &o.spec) });
        let world = Spec { on_grid: 0, ..Spec::default() };
        let grid = landed.unwrap_or(&world);
        let same_grid = |spec: &Spec| if on_own_grid(grid) { spec.on_grid == grid.on_grid } else { !on_own_grid(spec) };
        let (into, on, place) = if self.is_bricks() && same_grid(&self.spec) {
            (Goes::Edited, &self.spec, self.place)
        } else {
            let other = match hit {
                Some((_, form)) if form > 0 && self.others[form - 1].spec.form == Form::Bricks => Some(form - 1),
                _ => self.others.iter().position(|o| o.spec.form == Form::Bricks && same_grid(&o.spec)),
            };
            match other {
                Some(k) => (Goes::Other(k), &self.others[k].spec, self.others[k].place),
                None => (Goes::New, grid, [0; 3]),
            }
        };
        let grid = Spec { on_grid: on.on_grid, grid: on.grid, grid_at: on.grid_at, ..Spec::default() };
        let standing = DVec3::new(place[0] as f64, place[1] as f64, place[2] as f64) / 2.0;
        // where it landed, in the form's cells, and the face it landed on
        let (point, face) = match hit {
            Some((at, _)) => {
                let p = into_grid(&grid, at) - standing;
                let d = turned_way(grid.grid, dir, true);
                // (the axis on whose whole-cell plane the point lies is the face's; it faces back along the ray. On an edge, where it lies on two, the one the ray runs most along.)
                let off = |a: usize| (p[a] - p[a].round()).abs();
                let least = (0..3).map(off).fold(f64::INFINITY, f64::min);
                let axis = (0..3).filter(|&a| off(a) <= least + 1e-3).max_by(|&a, &b| d[a].abs().total_cmp(&d[b].abs())).unwrap_or(2);
                let mut out = [0; 3];
                out[axis] = if d[axis] > 0.0 { -1 } else { 1 };
                (p, out)
            }
            None => {
                // on the floor, if the ray comes down to it in front of the eye
                if dir.z >= -1e-6 {
                    return Err("Drop a brick on the floor or on a brick.".into());
                }
                let along = (floor - origin.z) / dir.z;
                if !(0.0..4000.0).contains(&along) {
                    return Err("Drop a brick nearer.".into());
                }
                (into_grid(&grid, origin + dir * along) - standing, [0, 0, 1])
            }
        };
        let mut brick = Brick::new(asset, [0; 3], self.brick_colour);
        if let Some(size) = size {
            brick.size = size;
        }
        let ext = brick.ext();
        let step = grain(&[brick]);
        // the brick it landed on, if it landed on one, in units of the form it goes into
        let under = hit.and_then(|(at, form)| self.box_under(form, at, dir, &grid, place));
        // against the face along its axis (on the face's unit), and across it as `across` says, on the grid of its steps
        brick.low = [0, 1, 2].map(|k| match out_of(face, k) {
            Some(true) => (2.0 * point[k]).round() as i32,
            Some(false) => (2.0 * point[k]).round() as i32 - 2 * ext[k],
            None if step[k] > 1 => to_step(across(2.0 * point[k], ext[k], under.map(|u| (u.0[k], u.1[k]))) + place[k], step[k]) - place[k],
            None => across(2.0 * point[k], ext[k], under.map(|u| (u.0[k], u.1[k]))),
        });
        let shift = self.room_in(into, &grid, place, &[brick], &[], [0; 3], face);
        if let Some(shift) = shift {
            brick.low = [0, 1, 2].map(|k| brick.low[k] + shift[k]);
        }
        Ok(Landing { asset, brick, into, grid, place, room: shift.is_some() })
    }

    /// A brick dropped from the palette: placed where [`State::landing`]
    /// says, and picked. Says what happened.
    pub fn drop_brick(&mut self, asset: u16, origin: DVec3, dir: DVec3, hit: Option<(DVec3, usize)>, floor: f64) -> String {
        self.drop_brick_sized(asset, None, origin, dir, hit, floor)
    }

    /// [`State::drop_brick`] at `size` (see [`State::landing_sized`]).
    pub fn drop_brick_sized(&mut self, asset: u16, size: Option<[i32; 3]>, origin: DVec3, dir: DVec3, hit: Option<(DVec3, usize)>, floor: f64) -> String {
        match self.landing_sized(asset, size, origin, dir, hit, floor) {
            Ok(landing) => self.place_landing(landing),
            Err(why) => why,
        }
    }

    /// Place a brick where `landing` says: into the form it names, made
    /// first if it is a new one. Refused, and nothing switched to or made,
    /// if there is no room there now: Claude may have put a brick there
    /// since it was shown. Says what happened.
    pub fn place_landing(&mut self, landing: Landing) -> String {
        let name = CATALOGUE.get(landing.asset as usize).map_or("brick".to_string(), |entry| entry.label.to_lowercase());
        let into = match landing.into {
            Goes::Other(k) if k >= self.others.len() => return format!("No room for a {name} there."),
            into => into,
        };
        if !landing.room || !self.fits(into, &landing.grid, landing.place, &[landing.brick], &[]) {
            return format!("No room for a {name} there.");
        }
        match into {
            Goes::Edited => {}
            Goes::Other(k) => self.activate(k),
            Goes::New => {
                let g = &landing.grid;
                let fresh = Spec { form: Form::Bricks, points: super::usual_points(Menu::Bricks, 0.0).0, on_grid: g.on_grid, grid: g.grid, grid_at: g.grid_at, bricks: Default::default(), ..Spec::default() };
                self.add_form_at(fresh, Some(landing.place));
                self.form = Menu::Bricks;
            }
        }
        std::sync::Arc::make_mut(&mut self.spec.bricks).push(landing.brick);
        self.selected = vec![self.spec.bricks.len() - 1];
        self.carried = None;
        self.scene += 1;
        format!("Placed a {name}")
    }

    /// A brick carried from the palette over the view, at a pixel whose ray
    /// runs from `origin` along `dir` (as [`State::landing`]): where it
    /// would land is kept in `carried`, for the view to draw it there.
    /// Nowhere to land (a ray into the sky) shows nothing.
    pub fn carry_brick(&mut self, asset: u16, origin: DVec3, dir: DVec3, hit: Option<(DVec3, usize)>, floor: f64) {
        self.carry_brick_sized(asset, None, origin, dir, hit, floor)
    }

    /// [`State::carry_brick`] at `size` (see [`State::landing_sized`]).
    pub fn carry_brick_sized(&mut self, asset: u16, size: Option<[i32; 3]>, origin: DVec3, dir: DVec3, hit: Option<(DVec3, usize)>, floor: f64) {
        let now = self.landing_sized(asset, size, origin, dir, hit, floor).ok();
        if now != self.carried {
            self.carried = now;
            self.scene += 1;
        }
    }

    /// No brick is carried over the view any more: it was let go, taken
    /// back over the panel, or put down with Escape.
    pub fn stop_carrying(&mut self) {
        if self.carried.take().is_some() {
            self.scene += 1;
        }
    }

    /// The brick carried from the palette, as the view draws it: its box on
    /// the cells of the form it would go into, where it stands in units
    /// (where that form stands, and the unit the brick stands off its cells:
    /// see `Brick::odd`), its grid's place and angle, its colour, and
    /// whether there is room for it.
    pub fn carried_drawn(&self) -> Option<(brickloft_core::shapes::CellBrick, [i32; 3], ([f64; 3], [f64; 4]), [u8; 4], bool)> {
        let l = self.carried.as_ref()?;
        let odd = l.brick.odd();
        Some((l.brick.cell(), [0, 1, 2].map(|k| l.place[k] + odd[k]), (l.grid.grid_at, l.grid.grid), l.brick.colour, l.room))
    }

    /// Move the bricks picked a unit (half a cell) at a time, to follow the pointer from
    /// `at` (where the drag has hold of them) to `hit`. A brick in the way
    /// stops them: they come to rest on top of it or beside it.
    ///
    /// With Ctrl held (`stack`, which a drag sets from the keys as it
    /// goes), they keep their height: dragged towards the camera on the
    /// plane facing it they went down through the floor, and the user asked
    /// for Ctrl to keep them level (2026-11-18). The drag is then on the
    /// level plane through the point held (see `State::drag`), and a brick
    /// in the way stops them short of it on that level, never on top. For a
    /// form, Ctrl means stack and not join; placed bricks never join, so
    /// the key is free for this.
    pub(super) fn move_bricks(&mut self, at: DVec3, hit: DVec3) {
        let picked = self.selection();
        if picked.is_empty() {
            return;
        }
        let mut by = [0, 1, 2].map(|k| ((hit[k] - at[k]) * 2.0).round() as i32);
        if let super::Lock::Axis(a) = self.lock {
            by[a] = 0;
        }
        let level = self.stack;
        if level {
            by[2] = 0;
        }
        let bricks: Vec<Brick> = picked.iter().map(|&n| self.spec.bricks[n]).collect();
        // (a studded brick by whole studs and plates, as it was placed)
        let step = grain(&bricks);
        let by = [0, 1, 2].map(|k| to_step(by[k], step[k]));
        if by == [0; 3] {
            return;
        }
        let by = if level { self.short_of(&bricks, &picked, by) } else { self.room_for(&bricks, &picked, by, [0; 3]) };
        let Some(by) = by.filter(|by| *by != [0; 3]) else { return };
        let all = std::sync::Arc::make_mut(&mut self.spec.bricks);
        for &n in &picked {
            all[n].low = [0, 1, 2].map(|k| all[n].low[k] + by[k]);
        }
        self.grab = Some(at + DVec3::new(by[0] as f64, by[1] as f64, by[2] as f64) / 2.0);
        self.scene += 1;
    }

    /// The furthest of `by` (units), or of whole units back along it towards none,
    /// that `bricks` (the form's bricks numbered `picked`) can be moved by
    /// without overlapping a brick: a move that stops short of what is in
    /// its way, and never goes round it. `None` if it cannot move at all.
    fn short_of(&self, bricks: &[Brick], picked: &[usize], by: [i32; 3]) -> Option<[i32; 3]> {
        let steps = by.iter().map(|v| v.abs()).max().unwrap_or(0);
        // (in the bricks' own steps, a studded brick's a stud or a plate: see `grain`)
        let step = grain(bricks);
        (1..=steps).rev().map(|s| [0, 1, 2].map(|k| to_step((by[k] as f64 * s as f64 / steps as f64).round() as i32, step[k]))).filter(|shift| *shift != [0; 3]).find(|shift| {
            let moved: Vec<Brick> = bricks.iter().map(|b| Brick { low: [0, 1, 2].map(|k| b.low[k] + shift[k]), ..*b }).collect();
            self.bricks_fit(&moved, picked)
        })
    }

    /// The middle of the bricks picked, and how far out their arrows reach,
    /// for the arrows that move them (see `State::gizmo`): out past the
    /// box round them by a few cells, so that the arrows stick out of the
    /// bricks they move. `None` with none picked.
    pub(super) fn picked_gizmo(&self) -> Option<(DVec3, [f64; 3])> {
        let picked = self.selection();
        let lo = [0, 1, 2].map(|k| picked.iter().map(|&n| self.spec.bricks[n].low[k]).min());
        let hi = [0, 1, 2].map(|k| picked.iter().map(|&n| self.spec.bricks[n].high()[k]).max());
        // (in cells, from units)
        let (lo, hi) = (DVec3::new(lo[0]? as f64, lo[1]? as f64, lo[2]? as f64) / 2.0, DVec3::new(hi[0]? as f64, hi[1]? as f64, hi[2]? as f64) / 2.0);
        let middle = super::out_of_grid(&self.spec, (lo + hi) / 2.0 + self.standing());
        Some((middle, [0, 1, 2].map(|k| (hi[k] - lo[k]) / 2.0 + 3.0)))
    }

    /// Move the bricks picked along arrow `axis`, a unit at a time, to where
    /// the cursor's ray passes the arrow's line, from where the arrow was
    /// taken hold of (`grab`, see `State::hold_arrow`). A brick in the way
    /// stops them short of it. Along the grid's own axis, which on a grid
    /// at an angle is not quite the world's axis the arrow is drawn along.
    pub(super) fn slide_bricks(&mut self, axis: usize, origin: DVec3, dir: DVec3) {
        let picked = self.selection();
        let Some(at) = self.grab.filter(|_| !picked.is_empty()) else { return };
        let Some(gone) = along_line(at, DVec3::AXES[axis], origin, dir) else { return };
        let bricks: Vec<Brick> = picked.iter().map(|&n| self.spec.bricks[n]).collect();
        let mut by = [0; 3];
        by[axis] = to_step((gone * 2.0).round() as i32, grain(&bricks)[axis]);
        if by == [0; 3] {
            return;
        }
        let Some(by) = self.short_of(&bricks, &picked, by) else { return };
        let all = std::sync::Arc::make_mut(&mut self.spec.bricks);
        for &n in &picked {
            all[n].low = [0, 1, 2].map(|k| all[n].low[k] + by[k]);
        }
        self.grab = Some(at + DVec3::AXES[axis] * by[axis] as f64 / 2.0);
        self.scene += 1;
    }

    /// The dots on the sides of the brick picked, while it is the only one:
    /// one on each side it may be resized along, and none on a basic brick,
    /// which has one size. In the form's cells. With several picked there
    /// are none, since a dot would resize one of them only and say nothing
    /// of which; the arrows move them all.
    pub(super) fn brick_sides(&self) -> Vec<(Handle, DVec3)> {
        let picked = self.selection();
        let [n] = picked[..] else { return Vec::new() };
        let b = self.spec.bricks[n];
        let (lo, hi) = (b.low, b.high());
        // (in cells, from units)
        let middle = DVec3::new((lo[0] + hi[0]) as f64, (lo[1] + hi[1]) as f64, (lo[2] + hi[2]) as f64) / 4.0;
        let mut sides = Vec::new();
        for axis in 0..3 {
            if b.asset().step(perm_of(b.orientation)[axis]).is_none() {
                continue;
            }
            for (side, at) in [(2 * axis, lo[axis]), (2 * axis + 1, hi[axis])] {
                let mut p = middle;
                p[axis] = at as f64 / 2.0;
                sides.push((Handle::Face(side), p));
            }
        }
        sides
    }

    /// How large the dot on side `side` of the brick picked is, as a radius
    /// in cells: an eighth of the shorter side of the face it is on, so
    /// that it grows and shrinks with the brick, up to [`MOST_FACE_DOT`]; but
    /// not under `least`, which the view gives as a few pixels on the
    /// screen (`lib.rs`), so that a dot far off can still be grabbed. A
    /// press is on a dot where the dot is drawn, so the dot is grabbed at
    /// the size it is seen.
    ///
    /// The user, 2026-11-18: "Shrink the dots further on small bricks." A
    /// dot sits in the middle of its face, so on screen the dot of a face
    /// turned towards the eye lies off the brick's middle by half the side
    /// times the sine of the angle between the eye's ray and the face's
    /// normal. Seen from 12 degrees above level, the dots of a 2 by 2 by 2
    /// microbrick at 0.35 covered its middle, and a press there to drag it
    /// resized it (in a hidden editor, its size along x went from 2 to 1).
    /// An eighth of the side leaves the middle clear until the eye is
    /// within about 15 degrees of looking straight at a face; a quarter, a
    /// dot half the side across, covers it within 30. No size clears it
    /// when the eye looks straight at a face: the dot is then on the middle.
    pub fn face_dot(&self, side: usize, least: f64) -> f64 {
        let Some(&n) = self.selection().last() else { return FACE_DOT };
        let (axis, ext) = ((side / 2).min(2), self.spec.bricks[n].ext());
        let across = ext[(axis + 1) % 3].min(ext[(axis + 2) % 3]);
        (across as f64 / 8.0).max(least).min(MOST_FACE_DOT)
    }

    /// Pull side `side` of the brick being resized to where the cursor's
    /// ray passes its axis, in the steps the game resizes its asset by, as
    /// far as there is room. The side opposite stays where it is.
    pub(super) fn resize_brick(&mut self, side: usize, origin: DVec3, dir: DVec3) {
        let Some(&n) = self.selection().last() else { return };
        let axis = (side / 2).min(2);
        let now = self.spec.bricks[n];
        let (start, at) = match self.resize_from {
            Some(pull) if pull.brick == n && pull.side == side && pull.left == now => (pull.start, pull.at),
            _ => {
                // (in cells, from units)
                let (lo, hi) = (now.low, now.high());
                let mut at = DVec3::new((lo[0] + hi[0]) as f64, (lo[1] + hi[1]) as f64, (lo[2] + hi[2]) as f64) / 4.0;
                at[axis] = if side % 2 == 0 { lo[axis] } else { hi[axis] } as f64 / 2.0;
                self.resize_from = Some(Pull { brick: n, side, start: now, at, left: now });
                (now, at)
            }
        };
        let Some(gone) = along_line(at + self.standing(), DVec3::AXES[axis], origin, dir) else { return };
        let local = perm_of(start.orientation)[axis];
        let Some(step) = start.asset().step(local) else { return };
        // (out from the brick is more, whichever side)
        let wanted = (if side % 2 == 0 { -gone } else { gone } / step as f64).round() as i32;
        let mut steps = wanted;
        loop {
            let mut size = start.size;
            size[local] += steps * step;
            let mut b = Brick { size, ..start };
            if side % 2 == 0 {
                b.low[axis] = start.high()[axis] - 2 * b.ext()[axis];
            }
            if b.asset().check(size).is_ok() && self.bricks_fit(&[b], &[n]) {
                if self.spec.bricks[n] != b {
                    std::sync::Arc::make_mut(&mut self.spec.bricks)[n] = b;
                    self.scene += 1;
                }
                if let Some(pull) = &mut self.resize_from {
                    pull.left = b;
                }
                return;
            }
            // as near as is allowed: back towards its size when the drag began
            if steps == 0 {
                return;
            }
            steps -= steps.signum();
        }
    }

    /// Turn the bricks picked a quarter turn about x, y or z (three, if
    /// `back`), about the middle of the box round them. Refused, with a
    /// word why, if they would then overlap a brick on their grid.
    pub fn turn_bricks(&mut self, axis: usize, back: bool) -> Result<(), String> {
        self.turn_bricks_by(super::turning::quarters(axis, if back { 3 } else { 1 }))
    }

    /// [`State::turn_bricks`] by any of the 24 orientations.
    pub fn turn_bricks_by(&mut self, turn: u8) -> Result<(), String> {
        let picked = self.selection();
        if picked.is_empty() {
            return Err("Pick a brick to turn first.".into());
        }
        let bricks: Vec<Brick> = picked.iter().map(|&n| self.spec.bricks[n]).collect();
        // the middle of their box, in units, to the unit below if it is half a unit
        let lo = [0, 1, 2].map(|k| bricks.iter().map(|b| b.low[k]).min().unwrap_or(0));
        let hi = [0, 1, 2].map(|k| bricks.iter().map(|b| b.high()[k]).max().unwrap_or(0));
        let about = [0, 1, 2].map(|k| (lo[k] + hi[k]).div_euclid(2));
        let turned: Vec<Brick> = bricks.iter().map(|b| b.turned(turn, about)).collect();
        if !self.bricks_fit(&turned, &picked) {
            return Err("Not turned: it would overlap another brick on its grid.".into());
        }
        let all = std::sync::Arc::make_mut(&mut self.spec.bricks);
        for (&n, b) in picked.iter().zip(turned) {
            all[n] = b;
        }
        self.scene += 1;
        Ok(())
    }

    /// Take the bricks picked out of the form. A form left with none is
    /// taken away too, unless it is the only form. Returns how many went.
    pub fn delete_bricks(&mut self) -> usize {
        let mut picked = self.selection();
        picked.sort_unstable();
        picked.dedup();
        let all = std::sync::Arc::make_mut(&mut self.spec.bricks);
        for &n in picked.iter().rev() {
            all.remove(n);
        }
        self.selected.clear();
        if self.spec.bricks.is_empty() && !self.others.is_empty() {
            self.remove_active();
        }
        self.scene += 1;
        picked.len()
    }

    /// A copy of each brick picked, set down beside them in the same form:
    /// Ctrl + D with bricks picked. The copies are picked after.
    pub fn duplicate_bricks(&mut self) -> Result<usize, String> {
        let picked = self.selection();
        if picked.is_empty() {
            return Err("Pick a brick to duplicate first.".into());
        }
        let bricks: Vec<Brick> = picked.iter().map(|&n| self.spec.bricks[n]).collect();
        let wide = bricks.iter().map(|b| b.high()[0]).max().unwrap_or(0) - bricks.iter().map(|b| b.low[0]).min().unwrap_or(0);
        let shift = self.room_for(&bricks, &[], [wide, 0, 0], [1, 0, 0]).ok_or("No room beside them for a copy.")?;
        let all = std::sync::Arc::make_mut(&mut self.spec.bricks);
        let first = all.len();
        all.extend(bricks.iter().map(|b| Brick { low: [0, 1, 2].map(|k| b.low[k] + shift[k]), ..*b }));
        self.selected = (first..all.len()).collect();
        self.scene += 1;
        Ok(bricks.len())
    }

    /// Paint the bricks picked `colour`, and place the next ones in it.
    pub fn paint_bricks(&mut self, colour: crate::paint::Rgba) {
        self.brick_colour = colour;
        let picked = self.selection();
        if picked.iter().all(|&n| self.spec.bricks[n].colour == colour) {
            return;
        }
        let all = std::sync::Arc::make_mut(&mut self.spec.bricks);
        for &n in &picked {
            all[n].colour = colour;
        }
        self.scene += 1;
    }

    /// The bricks picked, as the view draws their outline: each brick's
    /// box, a hair larger, on the form's cells, and where it stands in
    /// units (where the form stands, and the unit the brick stands off its
    /// cells: see `Brick::odd`).
    pub fn picked_bricks(&self) -> Vec<(brickloft_core::shapes::CellBrick, [i32; 3])> {
        self.selection().iter().map(|&n| self.spec.bricks[n]).map(|b| (b.cell(), [0, 1, 2].map(|k| self.place[k] + b.odd()[k]))).collect()
    }

    /// Put `brick` into the Bricks form being edited exactly where it says,
    /// for MCP: refused, with why, if the game has no such size of its
    /// asset or it would overlap a brick on its grid. Returns its number.
    pub fn place_exactly(&mut self, brick: Brick) -> Result<usize, String> {
        self.bricks_only()?;
        brick.asset().check(brick.size).map_err(|e| e.to_string())?;
        if !self.bricks_fit(&[brick], &[]) {
            return Err("not placed: it would overlap a brick on its grid".into());
        }
        std::sync::Arc::make_mut(&mut self.spec.bricks).push(brick);
        self.scene += 1;
        Ok(self.spec.bricks.len() - 1)
    }

    /// Move bricks `which` of the form being edited by `by` units, for MCP:
    /// refused, with why, if they would overlap a brick on their grid.
    pub fn move_exactly(&mut self, which: &[usize], by: [i32; 3]) -> Result<(), String> {
        self.bricks_only()?;
        self.numbered(which)?;
        let moved: Vec<Brick> = which.iter().map(|&n| Brick { low: [0, 1, 2].map(|k| self.spec.bricks[n].low[k] + by[k]), ..self.spec.bricks[n] }).collect();
        if !self.bricks_fit(&moved, which) {
            return Err("not moved: they would overlap a brick on their grid".into());
        }
        let all = std::sync::Arc::make_mut(&mut self.spec.bricks);
        for (&n, b) in which.iter().zip(moved) {
            all[n] = b;
        }
        self.scene += 1;
        Ok(())
    }

    /// Resize brick `n` to `size` in its own frame, its low corner kept,
    /// for MCP: refused, with why, if the game does not make its asset at
    /// that size or it would overlap a brick on its grid.
    pub fn resize_exactly(&mut self, n: usize, size: [i32; 3]) -> Result<(), String> {
        self.bricks_only()?;
        self.numbered(&[n])?;
        let b = Brick { size, ..self.spec.bricks[n] };
        b.asset().check(size).map_err(|e| e.to_string())?;
        if !self.bricks_fit(&[b], &[n]) {
            return Err("not resized: it would overlap a brick on its grid".into());
        }
        std::sync::Arc::make_mut(&mut self.spec.bricks)[n] = b;
        self.scene += 1;
        Ok(())
    }

    /// An error unless the form being edited is a Bricks form.
    fn bricks_only(&self) -> Result<(), String> {
        if self.is_bricks() { Ok(()) } else { Err("that form is not a Bricks form: add one with add_form and `form = bricks`".into()) }
    }

    /// An error unless every one of `which` is a brick of the form being edited.
    pub fn numbered(&self, which: &[usize]) -> Result<(), String> {
        let count = self.spec.bricks.len();
        match which.iter().find(|&&n| n >= count) {
            Some(n) => Err(format!("there is no brick {n}: the form has {count}, numbered from 0")),
            None if which.is_empty() => Err("name at least one brick, by its number from list_bricks".into()),
            None => Ok(()),
        }
    }

    /// Whether `other`, another form, would be moved into a Bricks form,
    /// which no form joins. (Used by the move of a form, which stops short
    /// of a Bricks form in its way as Ctrl stops it short of any form.)
    pub(super) fn is_placed(other: &Item) -> bool {
        other.spec.form == Form::Bricks
    }
}

/// Along axis `k`, which way out of the face `face` points: `Some(true)`
/// for out along +k, `Some(false)` for -k, `None` if the face is across k.
fn out_of(face: [i32; 3], k: usize) -> Option<bool> {
    (face[k] != 0).then_some(face[k] > 0)
}

/// For each world axis, the brick's own axis turned onto it.
fn perm_of(orientation: u8) -> [usize; 3] {
    brickloft_core::shapes::ORIENT[orientation as usize % 24].perm.map(|p| p as usize)
}

#[cfg(test)]
mod tests {
    use super::*;
    use brickloft_core::bricks::find;

    /// The eyedropper on a brick of a part on a grid of its own (a theta
    /// maze's wall in bricks, each segment on a turned grid): the colour that
    /// brick is drawn. It looked only among the form's own bricks, the floor,
    /// and found none.
    #[test]
    fn the_colour_at_a_brick_on_a_turned_grid_is_the_colour_it_is_drawn() {
        let mut state = State::new();
        state.form = Menu::Maze;
        state.preset();
        state.spec.maze.kind = brickloft_core::maze::Kind::Theta;
        let bricks = brickloft_core::pattern::STYLES.iter().position(|s| s.name == "bricks").unwrap();
        state.spec.mosaic = Some(brickloft_core::pattern::Mosaic { style: bricks, ..Default::default() });
        state.paint.mode = crate::paint::Mode::Pattern;
        state.refresh(|| 0.0);
        let parts = state.turned_painted();
        assert!(parts.len() > 10, "{} parts", parts.len());
        let mut tried = 0;
        for part in parts.iter().step_by(7) {
            // A brick on the wall's face (row 0), long enough that the middle
            // of its face is no other brick's, and away from the part's ends:
            // at a joint the neighbour's piece run on past it may stand a
            // tenth of a cell in front of its face (`curved::RUN_ON_STEP`),
            // and the eyedropper rightly finds that one first.
            let (lo, hi) = (part.bricks.iter().map(|(b, _)| b.min[0]).min().unwrap_or(0), part.bricks.iter().map(|(b, _)| b.min[0] + b.ext[0]).max().unwrap_or(0));
            let Some((b, colour)) = part.bricks.iter().find(|(b, c)| b.min[1] == 0 && b.ext[0] >= 3 && b.ext[2] >= 2 && b.min[0] >= lo + 3 && b.min[0] + b.ext[0] <= hi - 3 && c.is_some()) else { continue };
            let turn = brickloft_core::DMat3::from_cols_array_2d(&part.turn);
            let face = DVec3::new(b.min[0] as f64 + b.ext[0] as f64 / 2.0, 0.0, b.min[2] as f64 + b.ext[2] as f64 / 2.0);
            let world = crate::state::out_of_grid(&state.spec, DVec3::from_array(part.at) + turn * face + state.standing());
            // (looking into the wall through that face, along the part's y)
            assert_eq!(state.colour_at(0, world, turn.y_axis), *colour, "a brick at {:?} of the part at {:?}", b.min, part.at);
            tried += 1;
        }
        assert!(tried > 3, "{tried} bricks tried");
    }

    /// A workspace whose one form is a Bricks form holding `bricks`.
    fn holding(bricks: Vec<Brick>) -> State {
        let mut state = State::new();
        state.form = Menu::Bricks;
        state.preset();
        state.spec.bricks = std::sync::Arc::new(bricks);
        state.refresh(|| 0.0);
        state.record();
        state
    }

    fn no_overlap(state: &State) {
        assert_eq!(brickloft_core::bricks::first_overlap(&state.spec.bricks), None);
    }

    /// A press on a placed brick picks it, and a drag from there moves it,
    /// though the view's pick says the ray met it a little in front of its
    /// face, or a little behind, as a pick read from a depth buffer does:
    /// both of two bricks. The pick's point was taken as it was, a hair
    /// along the ray, and a point in front of the face was in no brick:
    /// the press picked nothing and the drag did nothing (the user,
    /// 2026-11-18, after a second brick was placed; see [`met`]). And a
    /// brick dropped on another, met so, lands on it.
    #[test]
    fn a_brick_pressed_where_the_pick_misses_its_face_a_little_is_picked_and_moved() {
        let round = find("B_1x1_Round").unwrap();
        let mut state = holding(vec![Brick::new(round, [0, 0, 0], [255; 4]), Brick::new(round, [40, 30, 0], [255; 4])]);
        let standing = state.standing();
        // seen from in front and above, along +y and down
        let dir = DVec3::new(0.2, 1.0, -0.45).normalize();
        for (n, face) in [(0, DVec3::new(2.5, 0.0, 3.0)), (1, DVec3::new(22.5, 15.0, 3.0))] {
            for off in [-0.3, -0.15, 0.0, 0.1] {
                let at = standing + face + dir * off;
                assert_eq!(state.brick_at(at, dir), Some(n), "brick {n}, met {off} along the ray from its face");
            }
            // pressed there, and dragged a cell and a half along x in the plane facing the eye
            let at = standing + face - dir * 0.15;
            state.selected.clear();
            assert_eq!(state.click_brick(at, dir, false), Some(true), "brick {n} was not picked");
            let was = state.spec.bricks[n].low;
            state.drag(Handle::Bricks, at - dir * 40.0 + DVec3::X * 1.5, dir, dir);
            assert_eq!(state.spec.bricks[n].low, [was[0] + 3, was[1], was[2]], "brick {n} did not move with the drag");
        }
        // dropped on the first brick's top, met a little above it: it stands on that brick
        let top = standing + DVec3::new(2.5, 2.5, 6.0);
        let down = DVec3::new(0.0, 0.0, -1.0);
        state.drop_brick(round, top - down * 40.0, down, Some((top - down * 0.15, 0)), 0.0);
        let placed = *state.spec.bricks.last().unwrap();
        assert_eq!(placed.low[2], 12, "a brick dropped on another's top did not land on it: {placed:?}");
    }

    /// Two bricks dropped on one spot of the floor do not overlap: the
    /// second comes to rest on the first. Dropped on a brick's side, a
    /// brick lands against that side.
    #[test]
    fn a_placed_brick_overlaps_nothing() {
        let mut state = holding(Vec::new());
        let down = DVec3::new(0.0, 0.0, -1.0);
        // twice on the floor at one spot, then on top of the second
        for hit in [None, None, Some((DVec3::new(1.0, 1.0, 4.0), 0))] {
            state.drop_brick(0, DVec3::new(1.0, 1.0, 40.0), down, hit, 0.0);
            state.refresh(|| 0.0);
        }
        assert_eq!(state.spec.bricks.len(), 3);
        no_overlap(&state);
        assert_eq!(state.spec.bricks.iter().map(|b| b.low).collect::<Vec<_>>(), vec![[0, 0, 0], [0, 0, 4], [0, 0, 8]], "stacked");
        // on the +x side of the bottom brick (which spans x 0 to 2 cells, 4 units), at mid height
        let pole = find("PB_DefaultPole").unwrap();
        state.drop_brick(pole, DVec3::new(10.0, 1.0, 1.0), DVec3::new(-1.0, 0.0, 0.0), Some((DVec3::new(2.0, 1.0, 1.0), 0)), 0.0);
        let last = *state.spec.bricks.last().unwrap();
        assert_eq!(last.low[0], 4, "against the side it landed on");
        no_overlap(&state);
    }

    /// A studded plate or brick keeps to the stud grid (the user,
    /// 2026-11-20): dropped anywhere on the floor its corner lands a whole
    /// number of studs (10 units) from the origin, a 1x1 brick dropped on a
    /// plate two studs wide stands on one of its studs and not between
    /// them, and a drag of 7 units moves it a stud and one of 3 not at all.
    /// A microbrick dropped beside them keeps its half microbricks.
    #[test]
    fn a_studded_brick_lands_and_moves_on_the_stud_grid() {
        let studded = find("PB_DefaultBrick").unwrap();
        let mut state = holding(Vec::new());
        let down = DVec3::new(0.0, 0.0, -1.0);
        state.drop_brick_sized(studded, Some([10, 10, 2]), DVec3::new(13.4, 7.7, 40.0), down, None, 0.0);
        let plate = *state.spec.bricks.last().unwrap();
        assert_eq!((plate.size, plate.low.map(|v| v.rem_euclid(10))), ([10, 10, 2], [0, 0, 0]), "{plate:?}");
        // on the plate's top, aimed at its middle: on a stud, flush with one side
        let top = state.standing() + DVec3::new(plate.low[0] as f64 / 2.0 + 5.0, plate.low[1] as f64 / 2.0 + 5.0, 2.0);
        state.drop_brick_sized(studded, Some([5, 5, 6]), top - down * 40.0, down, Some((top, 0)), 0.0);
        let brick = *state.spec.bricks.last().unwrap();
        assert!(brick.size == [5, 5, 6] && brick.low[2] == 4 && brick.low.iter().take(2).all(|v| v.rem_euclid(10) == 0), "{brick:?}");
        no_overlap(&state);
        // moved by a drag: whole studs only
        state.selected = vec![1];
        let was = state.spec.bricks[1].low;
        state.move_bricks(DVec3::ZERO, DVec3::new(1.5, 0.0, 0.0));
        assert_eq!(state.spec.bricks[1].low, was, "a drag of 3 units moved a studded brick");
        state.move_bricks(DVec3::ZERO, DVec3::new(3.5, 0.0, 0.0));
        assert_eq!(state.spec.bricks[1].low, [was[0] + 10, was[1], was[2]], "a drag of 7 units did not move it a stud");
        // a microbrick is not held to studs
        state.drop_brick(0, DVec3::new(31.3, 1.0, 40.0), down, None, 0.0);
        assert_eq!(state.spec.bricks.last().unwrap().low[0], 61);
    }

    /// Across the face it lands on, a dropped brick's middle goes to the
    /// unit nearest the pointer, or to a middle within a microbrick of it
    /// that lines it up with the brick under it: centred on it first, then
    /// flush with a side.
    #[test]
    fn a_dropped_brick_is_pulled_to_line_up_with_the_brick_under_it() {
        // a brick 5 cells wide (ext 5) on one 30 cells wide, from 0 to 60 units
        let under = Some((0, 60));
        // within a microbrick of the middle (30 units): centred, its low corner at 25
        assert_eq!([28.3, 30.0, 31.9].map(|aim| across(aim, 5, under)), [25; 3]);
        // within one of a side: flush with it
        assert_eq!((across(6.5, 5, under), across(54.0, 5, under)), (0, 50));
        // further from all three: its middle on the unit nearest the pointer, whichever parity
        assert_eq!((across(13.4, 5, under), across(20.6, 5, under)), (8, 16));
        // on the floor, nothing to line up with
        assert_eq!(across(13.4, 5, None), 8);
    }

    /// A round brick one stud (5 cells) wide dropped near the middle of a
    /// plate two studs wide stands centred on it, half a cell off the
    /// plate's cells, which it could not when bricks stood on whole cells;
    /// a microbrick one cell wide is moved centred on one two wide, half a
    /// cell at a time, by its arrow and by a drag of itself with Ctrl,
    /// which keeps its height.
    #[test]
    fn a_one_wide_brick_is_centred_on_a_two_wide_one() {
        let plate = Brick::new(find("B_2x2f_Plate_Center").unwrap(), [0, 0, 0], [255; 4]);
        let mut state = holding(vec![plate]);
        let down = DVec3::new(0.0, 0.0, -1.0);
        let round = find("B_1x1_Round").unwrap();
        assert_eq!(state.drop_brick(round, DVec3::new(5.3, 4.8, 40.0), down, Some((DVec3::new(5.3, 4.8, 2.0), 0)), 0.0), "Placed a 1x1 round brick");
        let b = state.spec.bricks[1];
        assert_eq!(b.low, [5, 5, 4], "not centred on the plate");
        assert_eq!([0, 1].map(|k| b.low[k] + b.high()[k]), [20, 20], "its middle is not the plate's");
        no_overlap(&state);
        // drawn on the cell below, with the unit added back where it is drawn
        state.refresh(|| 0.0);
        assert_eq!((b.cell().min, b.odd()), ([2, 2, 2], [1, 1, 0]));
        assert!(state.painted().iter().any(|(cell, _, form, place)| *form == 0 && cell.min == [2, 2, 2] && [0, 1, 2].map(|k| place[k] - state.place[k]) == [1, 1, 0]), "not drawn half a cell on");
        // a microbrick 1 cell wide on the corner of one 2 wide
        let two = Brick { size: [2, 2, 1], ..Brick::new(0, [0, 0, 0], [255; 4]) };
        let one = Brick { size: [1, 1, 1], ..Brick::new(0, [0, 0, 2], [255; 4]) };
        let mut state = holding(vec![two, one]);
        state.lock = crate::state::Lock::Free;
        state.selected = vec![1];
        // its x arrow taken hold of and dragged half a cell
        let (middle, reach) = state.gizmo().unwrap();
        let held = middle + DVec3::X * reach[0] * 0.7;
        assert!(state.hold_arrow(0, held + DVec3::Z * 30.0, down));
        state.drag(Handle::Slide(0), held + DVec3::new(0.5, 0.0, 30.0), down, down);
        assert_eq!(state.spec.bricks[1].low, [1, 0, 2], "the arrow did not move it half a cell");
        // and the brick itself dragged half a cell along y, and up, with Ctrl: its height kept
        state.grab = Some(DVec3::new(0.75, 0.5, 1.5));
        state.stack = true;
        state.move_bricks(DVec3::new(0.75, 0.5, 1.5), DVec3::new(0.75, 1.0, 4.0));
        assert_eq!(state.spec.bricks[1].low, [1, 1, 2], "not moved half a cell, on the level");
        assert_eq!([0, 1].map(|k| state.spec.bricks[1].low[k] + state.spec.bricks[1].high()[k]), [4, 4], "not centred");
        no_overlap(&state);
    }

    /// Overlap is judged in units: a brick half a cell into another is
    /// refused, and one that only touches another, half a cell along it,
    /// is placed; a move by one unit into a brick is refused whole.
    #[test]
    fn bricks_half_a_cell_into_another_overlap_and_touching_ones_do_not() {
        let cube = Brick::new(0, [0, 0, 0], [255; 4]);
        let mut state = holding(vec![cube]);
        assert!(state.place_exactly(Brick { low: [3, 0, 0], ..cube }).is_err(), "half a cell into it");
        assert!(state.place_exactly(Brick { low: [1, 3, 1], ..cube }).is_err());
        assert_eq!(state.place_exactly(Brick { low: [4, 1, 0], ..cube }), Ok(1), "touching its side, half a cell along");
        assert_eq!(state.place_exactly(Brick { low: [1, 1, 4], ..cube }), Ok(2), "touching its top, half a cell along both ways");
        assert!(state.move_exactly(&[1], [-1, 0, 0]).is_err());
        assert_eq!(state.spec.bricks[1].low, [4, 1, 0]);
        no_overlap(&state);
    }

    /// Bricks moved into another stop on it or beside it; a resize into
    /// another goes only as far as there is room; a turn into another is
    /// refused.
    #[test]
    fn moves_resizes_and_turns_never_overlap() {
        let wedge = Brick { size: [2, 2, 2], ..Brick::new(1, [0, 0, 0], [255; 4]) };
        let mut state = holding(vec![wedge, Brick { low: [8, 0, 0], ..wedge }]);
        state.selected = vec![0];
        state.move_bricks(DVec3::ZERO, DVec3::new(4.0, 0.0, 0.0));
        no_overlap(&state);
        assert_ne!(state.spec.bricks[0].low, [8, 0, 0]);
        // pulled out along +x from 0..2 cells towards the other brick at 4 cells (8 units): it stops there
        let mut state = holding(vec![wedge, Brick { low: [8, 0, 0], ..wedge }]);
        state.selected = vec![0];
        let sides = state.brick_sides();
        assert_eq!(sides.len(), 6, "a wedge resizes along all three axes, its slope too");
        state.resize_brick(1, DVec3::new(9.0, 1.0, 40.0), DVec3::new(0.0, 0.0, -1.0));
        assert_eq!(state.spec.bricks[0].high()[0], 8);
        no_overlap(&state);
        // a long brick beside another, turned about z, would cross it
        let long = Brick { size: [6, 1, 1], ..Brick::new(0, [0, 0, 0], [255; 4]) };
        let mut state = holding(vec![long, Brick { low: [4, 4, 0], ..Brick::new(0, [0, 0, 0], [255; 4]) }]);
        state.selected = vec![0];
        let before = state.spec.bricks.clone();
        assert!(state.turn_bricks(2, false).is_err());
        assert_eq!(state.spec.bricks, before);
        // with room, the turn is made
        let mut state = holding(vec![long]);
        state.selected = vec![0];
        state.turn_bricks(2, false).unwrap();
        assert_eq!(state.spec.bricks[0].ext(), [1, 6, 1]);
    }

    /// A side dot is an eighth of the shorter side of its face, held to the
    /// usual size on a large brick and to the least the view asks for on a
    /// small one: 2 by 2 by 2, a quarter of a cell; 4 across and more, as
    /// it was; a beam 1 by 1, an eighth on every face; a slab 1 thick, an
    /// eighth on its edges and the usual size on its top and bottom.
    #[test]
    fn side_dots_follow_the_size_of_their_faces() {
        let micro = Brick::new(find("PB_DefaultMicroBrick").unwrap(), [0, 0, 0], [255; 4]);
        let mut state = holding(vec![micro]);
        state.selected = vec![0];
        assert_eq!(state.spec.bricks[0].size, [2, 2, 2], "the microbrick a drop makes");
        assert!((0..6).all(|side| state.face_dot(side, 0.0) == 0.25));
        // the least the view asks for, and never over the most
        assert_eq!((state.face_dot(0, 0.3), state.face_dot(0, 2.0)), (0.3, MOST_FACE_DOT));
        // larger on a larger brick: an eighth of each face's shorter side
        let mut state = holding(vec![Brick { size: [4, 6, 20], ..micro }]);
        state.selected = vec![0];
        assert_eq!((0..6).map(|side| state.face_dot(side, 0.0)).collect::<Vec<_>>(), [0.75, 0.75, 0.5, 0.5, 0.5, 0.5]);
        // a beam 12 long and 1 by 1: an eighth of a cell on each face, its ends too
        let mut state = holding(vec![Brick { size: [12, 1, 1], ..micro }]);
        state.selected = vec![0];
        assert!((0..6).all(|side| state.face_dot(side, 0.0) == 0.125));
        // a slab 12 by 12 and 1 thick: its top and bottom at the most, its edges an eighth
        let mut state = holding(vec![Brick { size: [12, 12, 1], ..micro }]);
        state.selected = vec![0];
        assert_eq!((0..6).map(|side| state.face_dot(side, 0.0)).collect::<Vec<_>>(), [0.125, 0.125, 0.125, 0.125, MOST_FACE_DOT, MOST_FACE_DOT]);
        // a brick 40 across: no larger than the most
        let mut state = holding(vec![Brick { size: [40, 40, 40], ..micro }]);
        state.selected = vec![0];
        assert!((0..6).all(|side| state.face_dot(side, 0.0) == MOST_FACE_DOT));
        // nothing picked: the usual size
        state.selected.clear();
        assert_eq!(state.face_dot(0, 0.0), FACE_DOT);
    }

    /// The rules of each asset: a basic brick has no sides to pull and does
    /// not change; a plate is pulled across, never in thickness; a pole is
    /// pulled in its two widths apart and in its length.
    #[test]
    fn illegal_resizes_are_refused_by_asset() {
        let round = Brick::new(find("B_1x1_Round").unwrap(), [0, 0, 0], [255; 4]);
        let mut state = holding(vec![round]);
        state.selected = vec![0];
        assert!(state.brick_sides().is_empty());
        state.resize_brick(1, DVec3::new(9.0, 2.0, 40.0), DVec3::new(0.0, 0.0, -1.0));
        assert_eq!(state.spec.bricks[0], round);
        let plate = Brick::new(find("BP_SquarePlate").unwrap(), [0, 0, 0], [255; 4]);
        let mut state = holding(vec![plate]);
        state.selected = vec![0];
        assert_eq!(state.brick_sides().iter().map(|s| s.0).collect::<Vec<_>>(), (0..4).map(Handle::Face).collect::<Vec<_>>());
        // pulled 7 out along +x: a stud at a time, so 5
        state.resize_brick(1, DVec3::new(17.0, 5.0, 40.0), DVec3::new(0.0, 0.0, -1.0));
        assert_eq!(state.spec.bricks[0].size, [15, 10, 2]);
        let pole = Brick::new(find("PB_DefaultPole").unwrap(), [0, 0, 0], [255; 4]);
        let mut state = holding(vec![pole]);
        state.selected = vec![0];
        assert_eq!(state.brick_sides().len(), 6, "a pole: both widths and its length");
        state.resize_brick(3, DVec3::new(1.0, 5.0, 40.0), DVec3::new(0.0, 0.0, -1.0));
        assert_eq!(state.spec.bricks[0].size, [2, 5, 6], "an oval pole");
    }

    /// Bricks on another grid may share room with these; on the same grid,
    /// a brick of any form is in the way.
    #[test]
    fn bricks_on_other_grids_may_overlap() {
        let brick = Brick::new(0, [0, 0, 0], [255; 4]);
        let mut state = holding(vec![brick]);
        // a cube on the world's grid where the brick would go
        state.add_cube();
        let cube = state.full_spec();
        let cube_place = state.place;
        state.remove_active();
        let mut state = holding(vec![brick]);
        state.others.push(Item { bounds: state.bounds.map(|_| ([-50, -50, -50], [50, 50, 50])), built: std::sync::Arc::new(brickloft_core::spec::build(&cube).unwrap()), spec: cube.clone(), paint: Default::default(), place: cube_place, picked: false, owed: false });
        let into = |state: &State| state.bricks_fit(&[Brick { low: [cube_place[0], 0, 2], ..brick }], &[0]);
        assert!(!into(&state), "the cube is on the same grid");
        state.others[0].spec.on_grid = 3;
        state.others[0].spec.grid = [0.0, 0.0, 0.38268343, 0.9238795];
        state.spec.on_grid = 0;
        assert!(into(&state), "the cube is on a grid of its own");
    }

    /// A brick resized along x, then y, then z keeps all three sizes, and
    /// they stay through an undo and a redo of the second. Each pull began
    /// from the brick before the first and put the earlier sizes back (the
    /// user, 2026-11-18). The pointer is moved as the view moves it: a ray
    /// straight down for x and y, and one along -y for z.
    #[test]
    fn a_resize_along_one_axis_keeps_the_others() {
        let mut state = holding(vec![Brick::new(0, [0, 0, 0], [255; 4])]);
        state.selected = vec![0];
        let down = DVec3::new(0.0, 0.0, -1.0);
        // the +x side out to 6: a drag of several frames, let go of, and recorded as the panel records it
        for x in [3.0, 5.0, 6.0] {
            state.resize_brick(1, DVec3::new(x, 1.0, 40.0), down);
        }
        state.record();
        assert_eq!(state.spec.bricks[0].size, [6, 2, 2]);
        // then the +y side out to 5
        for y in [3.0, 5.0] {
            state.resize_brick(3, DVec3::new(1.0, y, 40.0), down);
        }
        state.record();
        assert_eq!(state.spec.bricks[0].size, [6, 5, 2], "the resize along y lost the one along x");
        // then the top out to 4
        state.resize_brick(5, DVec3::new(1.0, -40.0, 4.0), DVec3::new(0.0, 1.0, 0.0));
        state.record();
        assert_eq!(state.spec.bricks[0].size, [6, 5, 4], "the resize along z lost an earlier one");
        // the second taken back and given again; the first stays throughout
        state.undo();
        assert_eq!(state.spec.bricks[0].size, [6, 5, 2]);
        state.undo();
        assert_eq!(state.spec.bricks[0].size, [6, 2, 2]);
        state.redo();
        assert_eq!(state.spec.bricks[0].size, [6, 5, 2]);
        state.redo();
        assert_eq!(state.spec.bricks[0].size, [6, 5, 4]);
        // and a pull of the +x side after the undo (which lets the bricks picked go) starts from the brick as it is, not as it was before
        state.undo();
        state.selected = vec![0];
        state.resize_brick(1, DVec3::new(8.0, 1.0, 40.0), down);
        assert_eq!(state.spec.bricks[0].size, [8, 5, 2]);
        assert_eq!(state.spec.bricks[0].low, [0, 0, 0], "the side opposite moved");
    }

    /// A brick moved in a Bricks form slow enough to be built behind the
    /// window, as a large paste is, is drawn where it went once that build
    /// is done: the view is told its bricks have changed.
    #[test]
    fn a_brick_moved_in_a_form_built_behind_the_window_is_drawn_where_it_went() {
        let brick = Brick::new(0, [0, 0, 0], [255; 4]);
        let mut state = holding(vec![brick, Brick { low: [20, 0, 0], ..brick }]);
        // (as a form slow to build would leave it)
        state.build_ms = 1000.0;
        state.selected = vec![0];
        state.move_bricks(DVec3::ZERO, DVec3::new(0.0, 4.0, 0.0));
        assert!(!state.refresh_behind(|| 0.0) && state.fitting());
        // what the view draws from in this frame: the form as it is now, with the bricks it had
        let shown = state.drawn_from().0;
        let mut done = false;
        for _ in 0..4000 {
            if state.refresh_behind(|| 0.0) {
                done = true;
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        assert!(done, "the build behind the window never came");
        assert!(state.painted().iter().any(|(cell, ..)| cell.min == [0, 4, 0]), "the build has the brick where it was");
        assert!(state.drawn_from().0 != shown, "the view would go on drawing the brick where it was");
    }

    /// Placing, moving, resizing, turning and deleting are each one step to undo.
    #[test]
    fn each_change_is_one_step_to_undo() {
        let mut state = holding(Vec::new());
        let down = DVec3::new(0.0, 0.0, -1.0);
        state.drop_brick(0, DVec3::new(1.0, 1.0, 40.0), down, None, 0.0);
        state.record();
        state.selected = vec![0];
        state.move_bricks(DVec3::ZERO, DVec3::new(3.0, 0.0, 0.0));
        state.record();
        state.turn_bricks(0, false).unwrap();
        state.record();
        let steps = [state.spec.bricks.clone()];
        state.delete_bricks();
        state.record();
        assert!(state.spec.bricks.is_empty());
        state.undo();
        assert_eq!(state.spec.bricks, steps[0]);
        state.undo();
        state.undo();
        assert_eq!(state.spec.bricks[0].low, [0, 0, 0]);
        state.undo();
        assert!(state.spec.bricks.is_empty());
    }
}
