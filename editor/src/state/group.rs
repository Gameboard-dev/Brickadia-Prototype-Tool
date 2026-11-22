//! Groups: the forms of a prefab of several grids, moved as one.
//!
//! A prefab made in the game may have its bricks on several grids: the
//! world's, and grids of their own (a frozen grid set down beside a build,
//! a vehicle's, the parts of a build at an angle). Pasted, each grid is a
//! Bricks form on a grid of the same turn and place, and all of them are
//! one group (`Spec::group`, set by `brz::foreign`). Moving one of them as
//! a whole, by its bricks or by its arrows, moves the rest by as far in the
//! world: a level form by its place, a form on a grid of its own with its
//! grid. Always by whole units of the world, which is the step a level
//! form moves by, so that every form of the group keeps its place
//! relative to the others exactly, and is copied back to the game so.
//! (A form on a grid at an angle moved within its grid goes by units of
//! the grid's own axes, which are not whole units of the world: so in a
//! group it is moved with its grid instead, by the whole units of the
//! world nearest to where it was dragged.) The rings turn the grid of the
//! form being edited alone, as they do any grid.
//!
//! The group is part of each form's spec, so an undo step, which is a
//! snapshot of the specs and places (`State::record`), takes back a move
//! of the whole group, and a paste of one, at once.

use super::*;

/// Where every form stood before a drag of a form in a group (see
/// [`State::carry`]).
pub(super) struct Stood {
    place: [i32; 3],
    grid: [f64; 4],
    grid_at: [f64; 3],
    grab: Option<DVec3>,
    /// each other form's place and its grid's, in the order of `others`
    others: Vec<([i32; 3], [f64; 3])>,
}

impl State {
    /// The number of a group no form is in yet.
    pub(super) fn next_group(&self) -> u32 {
        std::iter::once(self.spec.group).chain(self.others.iter().map(|o| o.spec.group)).max().unwrap_or(0) + 1
    }

    /// Where everything stands before `handle` is dragged, if the form
    /// being edited is in a group and the handle moves it whole: taken hold
    /// of by its bricks, or by an arrow with no brick of it picked. `None`
    /// otherwise, and nothing is carried.
    pub(super) fn stood(&self, handle: Handle) -> Option<Stood> {
        let whole = handle == Handle::Move || (matches!(handle, Handle::Slide(_)) && self.selection().is_empty());
        (self.spec.group != 0 && whole).then(|| Stood { place: self.place, grid: self.spec.grid, grid_at: self.spec.grid_at, grab: self.grab, others: self.others.iter().map(|o| (o.place, o.spec.grid_at)).collect() })
    }

    /// After a drag of the form being edited, which was in a group: the
    /// rest of the group moved by as far as it went in the world, in whole
    /// units (see the module's note). `held_in_world` says whether what the
    /// drag has hold of (`grab`) is a point of the world, as an arrow's is,
    /// or of the form's grid, as its bricks' is.
    pub(super) fn carry(&mut self, stood: Stood, held_in_world: bool) {
        // (turned: the rings turn this grid alone)
        if self.spec.grid != stood.grid || stood.others.len() != self.others.len() {
            return;
        }
        let on = self.spec.on_grid;
        let within = [0, 1, 2].map(|k| self.place[k] - stood.place[k]);
        let by: [i32; 3] = if !on_own_grid(&self.spec) {
            within
        } else {
            // what it went in the world, in units: within its grid, turned as the grid is, and with it
            let went = turned_way(self.spec.grid, DVec3::new(within[0] as f64, within[1] as f64, within[2] as f64), false) + (DVec3::from_array(self.spec.grid_at) - DVec3::from_array(stood.grid_at)) * 2.0;
            let by = went.round().to_array().map(|v| v as i32);
            // and it goes so: back where it stood on its grid, with what moved on it with it, and its grid by that far
            if within != [0; 3] || went.to_array() != by.map(f64::from) {
                self.place = stood.place;
                for (other, (place, _)) in self.others.iter_mut().zip(&stood.others).filter(|(o, _)| o.spec.on_grid == on) {
                    other.place = *place;
                }
                self.set_grid(self.spec.grid, [0, 1, 2].map(|k| stood.grid_at[k] + by[k] as f64 / 2.0));
                let half = DVec3::new(by[0] as f64, by[1] as f64, by[2] as f64) / 2.0;
                self.grab = stood.grab.map(|g| if held_in_world { g + half } else { g });
            }
            by
        };
        if by == [0; 3] {
            return;
        }
        let group = self.spec.group;
        // the grids moved already: that of the form being edited, moved with it, and each moved here
        let mut moved: Vec<u32> = on_own_grid(&self.spec).then_some(on).into_iter().collect();
        for n in 0..self.others.len() {
            let (other, (place, at)) = (&self.others[n], stood.others[n]);
            // (a form that went with it, on its grid or picked with it, has gone already)
            if other.spec.group != group || other.place != place || other.spec.grid_at != at {
                continue;
            }
            if !on_own_grid(&other.spec) {
                self.others[n].place = [0, 1, 2].map(|k| place[k] + by[k]);
                continue;
            }
            let grid = other.spec.on_grid;
            if moved.contains(&grid) {
                continue;
            }
            moved.push(grid);
            for o in self.others.iter_mut().filter(|o| o.spec.on_grid == grid) {
                o.spec.grid_at = [0, 1, 2].map(|k| o.spec.grid_at[k] + by[k] as f64 / 2.0);
            }
        }
        self.scene += 1;
    }
}
