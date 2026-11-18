//! The Bricks form in the editor: placing bricks from the palette, picking
//! them, moving, resizing and turning them, all on the form's grid and none
//! into another brick on that grid (see `brickloft_core::bricks`).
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
//! Boxes are compared in game units, two to a cell, because two forms may
//! stand an odd unit apart. Forms are passed over by their bounds first, so
//! that a lawn of a hundred thousand bricks beside the bricks costs one
//! test of its box until a brick comes near it.

use super::{along_line, into_grid, on_own_grid, turned_way, Handle, Item, Menu, State};
use brickloft_core::bricks::{Brick, CATALOGUE};
use brickloft_core::spec::{Form, Spec};
use brickloft_core::DVec3;

/// What dragging a picked brick does: move it, or pull one of its sides.
/// A key for each, M and R, and a switch in the panel (the user asked for
/// the two modes, 2026-11-18).
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum BrickMode {
    #[default]
    Move,
    Resize,
}

/// How far a placed or moved brick is looked for a free place from where it
/// was asked to go, in cells.
const LOOK_FOR_ROOM: i32 = 64;

/// A box in game units on one grid: its low corner and one past its high one.
type Units = ([i32; 3], [i32; 3]);

/// A brick's box in units, in a form standing at `place` (units).
fn units(min: [i32; 3], ext: [i32; 3], place: [i32; 3]) -> Units {
    let lo = [0, 1, 2].map(|k| 2 * min[k] + place[k]);
    (lo, [0, 1, 2].map(|k| lo[k] + 2 * ext[k]))
}

fn meet(a: &Units, b: &Units) -> bool {
    (0..3).all(|k| a.0[k] < b.1[k] && b.0[k] < a.1[k])
}

/// The box round some boxes.
fn around(boxes: &[Units]) -> Option<Units> {
    let first = *boxes.first()?;
    Some(boxes.iter().fold(first, |(lo, hi), (l, h)| ([0, 1, 2].map(|k| lo[k].min(l[k])), [0, 1, 2].map(|k| hi[k].max(h[k])))))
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

    /// Every brick box in the way of the bricks of the form being edited,
    /// in units, near `near`: the form's own bricks but those numbered in
    /// `moving`, and the bricks of every other form on its grid.
    fn in_the_way(&self, moving: &[usize], near: &Units) -> Vec<Units> {
        let mut taken: Vec<Units> = self.spec.bricks.iter().enumerate().filter(|(n, _)| !moving.contains(n)).map(|(_, b)| units(b.min, b.ext(), self.place)).filter(|u| meet(u, near)).collect();
        for other in self.others.iter().filter(|o| self.in_my_way(&o.spec)) {
            let Some((lo, hi)) = other.bounds else { continue };
            if !meet(&units(lo, [0, 1, 2].map(|k| hi[k] - lo[k]), other.place), near) {
                continue;
            }
            taken.extend(other.built.bricks.iter().map(|b| units(b.min, b.ext, other.place)).filter(|u| meet(u, near)));
        }
        taken
    }

    /// Whether `bricks`, standing in the form being edited in place of
    /// those numbered `moving`, overlap nothing in their way.
    pub(super) fn bricks_fit(&self, bricks: &[Brick], moving: &[usize]) -> bool {
        let boxes: Vec<Units> = bricks.iter().map(|b| units(b.min, b.ext(), self.place)).collect();
        let Some(near) = around(&boxes) else { return true };
        let taken = self.in_the_way(moving, &near);
        // (and not into each other: a turn or a paste of several may)
        let among = boxes.iter().enumerate().any(|(i, a)| boxes[i + 1..].iter().any(|b| meet(a, b)));
        !among && !boxes.iter().any(|b| taken.iter().any(|t| meet(b, t)))
    }

    /// `bricks` moved by `by` cells, or as near that as they fit: the
    /// nearest free place out along `out`, then up, then to the sides, as a
    /// form stacked with Ctrl comes to rest on top of or beside what is in
    /// its way. `None` if there is none within [`LOOK_FOR_ROOM`].
    fn room_for(&self, bricks: &[Brick], moving: &[usize], by: [i32; 3], out: [i32; 3]) -> Option<[i32; 3]> {
        let shifted = |shift: [i32; 3]| -> Vec<Brick> { bricks.iter().map(|b| Brick { min: [0, 1, 2].map(|k| b.min[k] + shift[k]), ..*b }).collect() };
        if self.bricks_fit(&shifted(by), moving) {
            return Some(by);
        }
        let ways = [out, [0, 0, 1], [1, 0, 0], [-1, 0, 0], [0, 1, 0], [0, -1, 0]];
        for d in 1..=LOOK_FOR_ROOM {
            for way in ways.iter().filter(|w| **w != [0; 3]) {
                let shift = [0, 1, 2].map(|k| by[k] + way[k] * d);
                if self.bricks_fit(&shifted(shift), moving) {
                    return Some(shift);
                }
            }
        }
        None
    }

    /// The brick of the form being edited at a point of the view that a
    /// ray along `dir` has just met: the point is taken a hair further
    /// along the ray, into the brick and not into what it touches.
    pub fn brick_at(&self, at: DVec3, dir: DVec3) -> Option<usize> {
        let p = into_grid(&self.spec, at + dir * 0.01) - self.standing();
        let c = [p.x.floor() as i32, p.y.floor() as i32, p.z.floor() as i32];
        self.spec.bricks.iter().rposition(|b| {
            let hi = b.max();
            (0..3).all(|k| b.min[k] <= c[k] && c[k] < hi[k])
        })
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

    /// A brick dropped from the palette at a pixel whose ray runs from
    /// `origin` along `dir`: `hit` is where it met a brick and which form's
    /// (0 the form being edited), and `floor` the height of the floor drawn
    /// under everything, which it lands on if it met nothing.
    ///
    /// It goes into the form being edited if that is a Bricks form on the
    /// grid it lands on; else into a Bricks form already on that grid (the
    /// one it landed on, if it is one); else a new Bricks form is made on
    /// that grid. Fewer forms each holding more bricks: a brick dropped
    /// beside another is one form with it, and the forms list does not grow
    /// by one for every brick. Against the face it landed on, in the middle
    /// of where it landed across it, or as near as there is room. Says what
    /// happened.
    pub fn drop_brick(&mut self, asset: u16, origin: DVec3, dir: DVec3, hit: Option<(DVec3, usize)>, floor: f64) -> String {
        let Some(entry) = CATALOGUE.get(asset as usize) else { return "No such brick.".into() };
        // the grid it lands on: that of the form it landed on, or the world's
        let landed: Option<Spec> = hit.and_then(|(_, form)| if form == 0 { Some(self.full_spec()) } else { self.others.get(form - 1).map(|o| o.spec.clone()) });
        let world = Spec { on_grid: 0, ..Spec::default() };
        let grid = landed.clone().unwrap_or(world);
        let same_grid = |spec: &Spec| if on_own_grid(&grid) { spec.on_grid == grid.on_grid } else { !on_own_grid(spec) };
        if !(self.is_bricks() && same_grid(&self.spec)) {
            let into = match hit {
                Some((_, form)) if form > 0 && self.others[form - 1].spec.form == Form::Bricks => Some(form - 1),
                _ => self.others.iter().position(|o| o.spec.form == Form::Bricks && same_grid(&o.spec)),
            };
            match into {
                Some(other) => self.activate(other),
                None => {
                    let fresh = Spec { form: Form::Bricks, points: super::usual_points(Menu::Bricks, 0.0).0, on_grid: grid.on_grid, grid: grid.grid, grid_at: grid.grid_at, bricks: Default::default(), ..Spec::default() };
                    self.add_form_at(fresh, Some([0; 3]));
                    self.form = Menu::Bricks;
                }
            }
        }
        // where it landed, in the form's cells, and the face it landed on
        let (point, face) = match hit {
            Some((at, _)) => {
                let p = into_grid(&self.spec, at) - self.standing();
                let d = turned_way(self.spec.grid, dir, true);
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
                    return "Drop a brick on the floor or on a brick.".into();
                }
                let along = (floor - origin.z) / dir.z;
                if !(0.0..4000.0).contains(&along) {
                    return "Drop a brick nearer.".into();
                }
                (into_grid(&self.spec, origin + dir * along) - self.standing(), [0, 0, 1])
            }
        };
        let mut brick = Brick::new(asset, [0; 3], self.brick_colour);
        let ext = brick.ext();
        // against the face along its axis, and centred on the point across it
        brick.min = [0, 1, 2].map(|k| match out_of(face, k) {
            Some(true) => point[k].round() as i32,
            Some(false) => point[k].round() as i32 - ext[k],
            None => (point[k] - ext[k] as f64 / 2.0).round() as i32,
        });
        let Some(shift) = self.room_for(&[brick], &[], [0; 3], face) else { return format!("No room for a {} there.", entry.label.to_lowercase()) };
        brick.min = [0, 1, 2].map(|k| brick.min[k] + shift[k]);
        std::sync::Arc::make_mut(&mut self.spec.bricks).push(brick);
        self.selected = vec![self.spec.bricks.len() - 1];
        self.scene += 1;
        format!("Placed a {}", entry.label.to_lowercase())
    }

    /// Move the bricks picked by whole cells, to follow the pointer from
    /// `at` (where the drag has hold of them) to `hit`. A brick in the way
    /// stops them: they come to rest on top of it or beside it.
    pub(super) fn move_bricks(&mut self, at: DVec3, hit: DVec3) {
        let picked = self.selection();
        if picked.is_empty() {
            return;
        }
        let mut by = [0, 1, 2].map(|k| (hit[k] - at[k]).round() as i32);
        if let super::Lock::Axis(a) = self.lock {
            by[a] = 0;
        }
        if by == [0; 3] {
            return;
        }
        let bricks: Vec<Brick> = picked.iter().map(|&n| self.spec.bricks[n]).collect();
        let Some(by) = self.room_for(&bricks, &picked, by, [0; 3]) else { return };
        let all = std::sync::Arc::make_mut(&mut self.spec.bricks);
        for &n in &picked {
            all[n].min = [0, 1, 2].map(|k| all[n].min[k] + by[k]);
        }
        self.grab = Some(at + DVec3::new(by[0] as f64, by[1] as f64, by[2] as f64));
        self.scene += 1;
    }

    /// The dots on the sides of the brick being resized (the last one
    /// picked), in Resize mode: one on each side it may be resized along,
    /// and none on a basic brick, which has one size. In the form's cells.
    pub(super) fn brick_sides(&self) -> Vec<(Handle, DVec3)> {
        let Some(&n) = self.selection().last() else { return Vec::new() };
        if self.brick_mode != BrickMode::Resize {
            return Vec::new();
        }
        let b = self.spec.bricks[n];
        let (lo, hi) = (b.min, b.max());
        let middle = DVec3::new((lo[0] + hi[0]) as f64, (lo[1] + hi[1]) as f64, (lo[2] + hi[2]) as f64) / 2.0;
        let mut sides = Vec::new();
        for axis in 0..3 {
            if b.asset().step(perm_of(b.orientation)[axis]).is_none() {
                continue;
            }
            for (side, at) in [(2 * axis, lo[axis]), (2 * axis + 1, hi[axis])] {
                let mut p = middle;
                p[axis] = at as f64;
                sides.push((Handle::Face(side), p));
            }
        }
        sides
    }

    /// Pull side `side` of the brick being resized to where the cursor's
    /// ray passes its axis, in the steps the game resizes its asset by, as
    /// far as there is room. The side opposite stays where it is.
    pub(super) fn resize_brick(&mut self, side: usize, origin: DVec3, dir: DVec3) {
        let Some(&n) = self.selection().last() else { return };
        let axis = (side / 2).min(2);
        let (start, at) = match self.resize_from {
            Some((m, start, at)) if m == n => (start, at),
            _ => {
                let b = self.spec.bricks[n];
                let mut at = DVec3::new((b.min[0] + b.max()[0]) as f64, (b.min[1] + b.max()[1]) as f64, (b.min[2] + b.max()[2]) as f64) / 2.0;
                at[axis] = if side % 2 == 0 { b.min[axis] } else { b.max()[axis] } as f64;
                self.resize_from = Some((n, b, at));
                (b, at)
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
                b.min[axis] = start.max()[axis] - b.ext()[axis];
            }
            if b.asset().check(size).is_ok() && self.bricks_fit(&[b], &[n]) {
                if self.spec.bricks[n] != b {
                    std::sync::Arc::make_mut(&mut self.spec.bricks)[n] = b;
                    self.scene += 1;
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
        use brickloft_core::shapes::{compose, quarter, UPRIGHT};
        let picked = self.selection();
        if picked.is_empty() {
            return Err("Pick a brick to turn first.".into());
        }
        let mut turn = UPRIGHT;
        for _ in 0..if back { 3 } else { 1 } {
            turn = compose(turn, quarter(axis % 3));
        }
        let bricks: Vec<Brick> = picked.iter().map(|&n| self.spec.bricks[n]).collect();
        // twice the middle of their box, made even so that every turned box lands on the cells
        let lo = [0, 1, 2].map(|k| bricks.iter().map(|b| b.min[k]).min().unwrap_or(0));
        let hi = [0, 1, 2].map(|k| bricks.iter().map(|b| b.max()[k]).max().unwrap_or(0));
        let about2 = [0, 1, 2].map(|k| 2 * ((lo[k] + hi[k]) as f64 / 2.0).round() as i32);
        let turned: Vec<Brick> = bricks.iter().map(|b| b.turned(turn, about2)).collect();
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
        let wide = bricks.iter().map(|b| b.max()[0]).max().unwrap_or(0) - bricks.iter().map(|b| b.min[0]).min().unwrap_or(0);
        let shift = self.room_for(&bricks, &[], [wide, 0, 0], [1, 0, 0]).ok_or("No room beside them for a copy.")?;
        let all = std::sync::Arc::make_mut(&mut self.spec.bricks);
        let first = all.len();
        all.extend(bricks.iter().map(|b| Brick { min: [0, 1, 2].map(|k| b.min[k] + shift[k]), ..*b }));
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
    /// box, a hair larger, in the form's cells.
    pub fn picked_bricks(&self) -> Vec<brickloft_core::shapes::CellBrick> {
        self.selection().iter().map(|&n| self.spec.bricks[n].cell()).collect()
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

    /// Move bricks `which` of the form being edited by `by` cells, for MCP:
    /// refused, with why, if they would overlap a brick on their grid.
    pub fn move_exactly(&mut self, which: &[usize], by: [i32; 3]) -> Result<(), String> {
        self.bricks_only()?;
        self.numbered(which)?;
        let moved: Vec<Brick> = which.iter().map(|&n| Brick { min: [0, 1, 2].map(|k| self.spec.bricks[n].min[k] + by[k]), ..self.spec.bricks[n] }).collect();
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
        assert_eq!(state.spec.bricks.iter().map(|b| b.min).collect::<Vec<_>>(), vec![[0, 0, 0], [0, 0, 2], [0, 0, 4]], "stacked");
        // on the +x side of the bottom brick (which spans x 0 to 2), at mid height
        let pole = find("PB_DefaultPole").unwrap();
        state.drop_brick(pole, DVec3::new(10.0, 1.0, 1.0), DVec3::new(-1.0, 0.0, 0.0), Some((DVec3::new(2.0, 1.0, 1.0), 0)), 0.0);
        let last = *state.spec.bricks.last().unwrap();
        assert_eq!(last.min[0], 2, "against the side it landed on");
        no_overlap(&state);
    }

    /// Bricks moved into another stop on it or beside it; a resize into
    /// another goes only as far as there is room; a turn into another is
    /// refused.
    #[test]
    fn moves_resizes_and_turns_never_overlap() {
        let wedge = Brick { size: [2, 2, 2], ..Brick::new(1, [0, 0, 0], [255; 4]) };
        let mut state = holding(vec![wedge, Brick { min: [4, 0, 0], ..wedge }]);
        state.selected = vec![0];
        state.move_bricks(DVec3::ZERO, DVec3::new(4.0, 0.0, 0.0));
        no_overlap(&state);
        assert_ne!(state.spec.bricks[0].min, [4, 0, 0]);
        // pulled out along +x from 0..2 towards the other brick at 4: it stops at 4
        let mut state = holding(vec![wedge, Brick { min: [4, 0, 0], ..wedge }]);
        state.selected = vec![0];
        state.brick_mode = BrickMode::Resize;
        let sides = state.brick_sides();
        assert_eq!(sides.len(), 6, "a wedge resizes along all three axes, its slope too");
        state.resize_brick(1, DVec3::new(9.0, 1.0, 40.0), DVec3::new(0.0, 0.0, -1.0));
        assert_eq!(state.spec.bricks[0].max()[0], 4);
        no_overlap(&state);
        // a long brick beside another, turned about z, would cross it
        let long = Brick { size: [6, 1, 1], ..Brick::new(0, [0, 0, 0], [255; 4]) };
        let mut state = holding(vec![long, Brick { min: [2, 2, 0], ..Brick::new(0, [0, 0, 0], [255; 4]) }]);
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

    /// The rules of each asset: a basic brick has no sides to pull and does
    /// not change; a plate is pulled across, never in thickness; a pole is
    /// pulled in its two widths apart and in its length.
    #[test]
    fn illegal_resizes_are_refused_by_asset() {
        let round = Brick::new(find("B_1x1_Round").unwrap(), [0, 0, 0], [255; 4]);
        let mut state = holding(vec![round]);
        (state.selected, state.brick_mode) = (vec![0], BrickMode::Resize);
        assert!(state.brick_sides().is_empty());
        state.resize_brick(1, DVec3::new(9.0, 2.0, 40.0), DVec3::new(0.0, 0.0, -1.0));
        assert_eq!(state.spec.bricks[0], round);
        let plate = Brick::new(find("BP_SquarePlate").unwrap(), [0, 0, 0], [255; 4]);
        let mut state = holding(vec![plate]);
        (state.selected, state.brick_mode) = (vec![0], BrickMode::Resize);
        assert_eq!(state.brick_sides().iter().map(|s| s.0).collect::<Vec<_>>(), (0..4).map(Handle::Face).collect::<Vec<_>>());
        // pulled 7 out along +x: a stud at a time, so 5
        state.resize_brick(1, DVec3::new(17.0, 5.0, 40.0), DVec3::new(0.0, 0.0, -1.0));
        assert_eq!(state.spec.bricks[0].size, [15, 10, 2]);
        let pole = Brick::new(find("PB_DefaultPole").unwrap(), [0, 0, 0], [255; 4]);
        let mut state = holding(vec![pole]);
        (state.selected, state.brick_mode) = (vec![0], BrickMode::Resize);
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
        state.others.push(Item { bounds: state.bounds.map(|_| ([-50, -50, -50], [50, 50, 50])), built: brickloft_core::spec::build(&cube).unwrap(), spec: cube.clone(), paint: Default::default(), place: cube_place, picked: false, owed: false });
        let into = |state: &State| state.bricks_fit(&[Brick { min: [cube_place[0] / 2, 0, 1], ..brick }], &[0]);
        assert!(!into(&state), "the cube is on the same grid");
        state.others[0].spec.on_grid = 3;
        state.others[0].spec.grid = [0.0, 0.0, 0.38268343, 0.9238795];
        state.spec.on_grid = 0;
        assert!(into(&state), "the cube is on a grid of its own");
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
        assert_eq!(state.spec.bricks[0].min, [0, 0, 0]);
        state.undo();
        assert!(state.spec.bricks.is_empty());
    }
}
