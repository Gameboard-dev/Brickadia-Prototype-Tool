//! The handles in the view (dots, rings and arrows), grids, and what dragging them does.

use super::*;

impl State {
    /// The direction the radius handle sits in, from the centre.
    pub(super) fn radius_dir(&self) -> DVec3 {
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
        self.turn_by(turning::quarters(axis, if back { 3 } else { 1 }));
    }

    /// Turn the form being edited by `turn`, one of the 24 orientations,
    /// within its grid: after the turns it has. In a Bricks form, the
    /// bricks picked, or else all of them.
    pub fn turn_by(&mut self, turn: u8) {
        // (placed bricks are turned themselves, the picked or else all of them: a turn of the form would make bricks the game has not got)
        if self.is_bricks() {
            let kept = self.selected.clone();
            if self.selection().is_empty() {
                self.selected = (0..self.spec.bricks.len()).collect();
            }
            if let Err(why) = self.turn_bricks_by(turn) {
                self.toast = Some((why, None));
            }
            self.selected = kept;
            return;
        }
        self.spec.turned = brickloft_core::shapes::compose(self.spec.turned, turn);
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
    /// making, so while any is joined each answer holds a print of the
    /// bricks the join gives that form ([`State::prints`]), and changes
    /// with them; a form the change of another left as it was is not made
    /// again.
    pub fn drawn_from(&self) -> (DrawnFrom, Vec<DrawnFrom>) {
        // (not while a form is dragged, when joined forms are drawn each as its own: 0 for all, see `prints`)
        let prints = self.prints();
        let own = (Spec { grid: LEVEL, grid_at: [0.0; 3], ..self.full_spec() }, self.paint.clone(), [0; 3], false, self.built.bricks.len(), self.built.unmeasured, Some(prints[0]), self.built_from.clone());
        // (the others' bricks are made with them, and are never behind them)
        let rest = self.others.iter().zip(&prints[1..]).map(|(o, &print)| (o.spec.clone(), o.paint.clone(), o.place, o.picked, o.built.bricks.len(), o.built.unmeasured, Some(print), None)).collect();
        (own, rest)
    }

    /// Each form's grid, the one being edited first: where it is, and its angle.
    pub fn grids(&self) -> Vec<([f64; 3], [f64; 4])> {
        std::iter::once((self.spec.grid_at, self.spec.grid)).chain(self.others.iter().map(|o| (o.spec.grid_at, o.spec.grid))).collect()
    }

    /// The angle of the cursor's ray round ring `axis`: where the ray meets
    /// the ring's plane, as an angle about the ring's middle. `None` if the
    /// ring is seen edge on.
    pub(super) fn round_ring(&self, axis: usize, about: DVec3, origin: DVec3, dir: DVec3) -> Option<f64> {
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

    /// Whether the arch being edited has its two feet at different heights.
    pub fn uneven_feet(&self) -> bool {
        matches!(self.spec.form, brickloft_core::spec::Form::Arch(_)) && self.spec.points.len() >= 2 && self.spec.points[0].z != self.spec.points[self.spec.points.len() - 1].z
    }

    /// Set the arch's two feet at one height, the mean of their two (on
    /// the half microbrick the dots stand on), each where it is across, so
    /// that the span is unchanged (the user, 2026-11-24: "Could we add a
    /// button to level the feet, in the same arch controls"). A Conic's
    /// middle dot stays where it is. Returns whether it was done: not
    /// where the feet are level already.
    pub fn level_feet(&mut self) -> bool {
        if !self.uneven_feet() {
            return false;
        }
        let last = self.spec.points.len() - 1;
        let z = snap((self.spec.points[0].z + self.spec.points[last].z) / 2.0);
        self.spec.points[0].z = z;
        self.spec.points[last].z = z;
        self.built_from = None;
        self.scene += 1;
        true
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

    /// Choose touch `i` of a lawn for the panel to change, if it is a
    /// river's point, a pond's or a point of its shore: clicked, before it
    /// is dragged at all, so that its river's line is drawn (see
    /// [`State::guide_dots`]).
    pub fn choose_touch(&mut self, i: usize) {
        if self.is_grass() && self.spec.pulls.get(i).is_some_and(|(_, by)| brickloft_core::spec::is_shaped(*by)) {
            self.touched = Some(i);
        }
    }

    /// The line of the river or the shore of the pond the touch the panel
    /// is changing belongs to, as small dots every three cells along it
    /// (`State::touched`, the river point or pond point last dragged): the
    /// Spline form's curve through its points (`curves::catmull_rom`), the
    /// one the build lays the river's bed along and the pond's shore is
    /// (`brickloft_core::spec::RIVER`, `POND_POINT`), on the lawn's level
    /// where their dots are. None for any other touch. Not handles: they
    /// are not taken hold of, only show which points make one river and
    /// where it runs between them (the user, 2026-11-24: "'select' a river
    /// and pull out its meander").
    pub fn guide_dots(&self) -> Vec<DVec3> {
        use brickloft_core::spec::{is_pond, is_pond_point, river_point};
        let Some(i) = self.touched.filter(|_| self.is_grass()) else { return Vec::new() };
        let pulls = &self.spec.pulls;
        let Some(&(_, by)) = pulls.get(i) else { return Vec::new() };
        let (points, closed): (Vec<DVec3>, bool) = if river_point(by).is_some() {
            let start = (0..=i).rev().find(|j| river_point(pulls[*j].1) == Some(true)).unwrap_or(i);
            let end = (start + 1..pulls.len()).find(|j| river_point(pulls[*j].1) != Some(false)).unwrap_or(pulls.len());
            (pulls[start..end].iter().map(|p| p.0).collect(), false)
        } else if is_pond(by) || is_pond_point(by) {
            let pond = if is_pond(by) { i } else { (0..i).rev().find(|j| !is_pond_point(pulls[*j].1)).unwrap_or(i) };
            (pulls[pond + 1..].iter().take_while(|p| is_pond_point(p.1)).map(|p| p.0).collect(), true)
        } else {
            return Vec::new();
        };
        let Ok(line) = brickloft_core::curves::catmull_rom(&points, closed) else { return Vec::new() };
        let (turn, standing) = (brickloft_core::spec::Turn::of(&self.spec.snapped()), self.standing());
        let (mut out, mut gone) = (Vec::new(), 0.0);
        for w in line.windows(2) {
            let long = w[0].distance(w[1]);
            while gone <= long {
                out.push(out_of_grid(&self.spec, turn.point(w[0].lerp(w[1], gone / long.max(1e-9)) - standing) + standing));
                gone += 3.0;
            }
            gone -= long;
        }
        out
    }

    /// The dots of the form as it is fitted, before it is turned: where
    /// dragging works, since the form's points and sizes are kept that way.
    pub(super) fn dots(&self) -> Vec<(Handle, DVec3)> {
        let p = &self.spec.points;
        // (a Bricks form's point is not read, and has no dot: its bricks are where they are)
        // (a landscape's dots where its edge is, the foot of the slope grown round it: see `State::grown_out`)
        let mut all: Vec<(Handle, DVec3)> = p.iter().enumerate().filter(|_| !self.is_bricks()).map(|(i, q)| (Handle::Point(i), *q + self.grown_out(i))).collect();
        // a touch on grass's ground, the only added points there are, is shown on the ground as that touch left it at its middle: for a push, as high as it pushed
        // (and not the terrain Randomize laid, which is no touch of the brush and has nothing at its middle to take hold of: see `brickloft_core::spec::TERRAIN`)
        all.extend(self.spec.pulls.iter().enumerate().filter(|(_, (_, by))| !brickloft_core::spec::is_terrain(*by)).map(|(i, (at, by))| (Handle::Pull(i), pull_dot(*at, *by))));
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
    pub(super) fn grid_box(&self) -> Option<(DVec3, DVec3)> {
        self.box_of(false)
    }

    /// [`State::grid_box`], or with `picked` the box of only the form being
    /// edited and those on its grid picked with it.
    pub(super) fn box_of(&self, picked: bool) -> Option<(DVec3, DVec3)> {
        let corner = |c: [i32; 3], place: [i32; 3]| DVec3::new(c[0] as f64 + place[0] as f64 / 2.0, c[1] as f64 + place[1] as f64 / 2.0, c[2] as f64 + place[2] as f64 / 2.0);
        let mine = self.bounds.map(|b| (b, self.place));
        let theirs = self.others.iter().filter(|o| o.spec.on_grid == self.spec.on_grid && (o.picked || !picked)).filter_map(|o| o.bounds.map(|b| (b, o.place)));
        mine.into_iter().chain(theirs).map(|((lo, hi), place)| (corner(lo, place), corner(hi, place))).reduce(|a, b| (a.0.min(b.0), a.1.max(b.1)))
    }

    /// Set the angle and place of the grid being edited, for every form on it.
    pub(super) fn set_grid(&mut self, grid: [f64; 4], at: [f64; 3]) {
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
    pub(super) fn slide_grid(&mut self, axis: usize, origin: DVec3, dir: DVec3) {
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
                let moved: Vec<(std::borrow::Cow<[CellBrick]>, [i32; 3])> = std::iter::once((&*self.built, &self.spec, self.place)).chain(self.others.iter().filter(|o| goes(o)).map(|o| (&*o.built, &o.spec, o.place))).filter(|m| m.1.blend.is_none()).flat_map(|(built, spec, place)| lots(built, spec, place)).collect();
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
    /// [`State::add_copy`]).
    pub(super) fn fresh_cube(&self) -> Spec {
        let fresh = Spec::default();
        let radius = fresh.radius.floor() + 0.5; // as `preset_settings` starts one
        let (points, _) = usual_points(Menu::Cube, radius);
        Spec { form: Form::Cube, points, radius, fill: true, ..fresh }
    }

    /// The number of a grid no form is on yet.
    pub(super) fn next_grid(&self) -> u32 {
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
    /// A copy is in no group: it is set down apart from the prefab it was
    /// copied from, and is not one of its parts.
    pub fn add_copy(&mut self) {
        let paint = self.paint.clone();
        self.add_form(Spec { group: 0, ..self.full_spec() });
        self.paint = paint;
    }

    /// Whether another form can be in the way of the one being edited:
    /// one on its own grid, or, the world's grid being one grid however
    /// many level groups share it, any level form when this one is level.
    pub(super) fn in_my_way(&self, other: &Spec) -> bool {
        other.on_grid == self.spec.on_grid || (!on_own_grid(other) && !on_own_grid(&self.spec))
    }

    /// Where along arrow `axis` the ray from the eye through the cursor
    /// comes nearest it, as a point; `None` if the ray runs along the arrow
    /// or meets it implausibly far off.
    pub(super) fn on_arrow(&self, axis: usize, origin: DVec3, dir: DVec3) -> Option<DVec3> {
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
    pub fn move_by(&mut self, by: [i32; 3], held: DVec3) {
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
    /// its drag plane. A form of a group moved whole takes the rest of its
    /// group with it (see `state::group`).
    pub fn drag(&mut self, handle: Handle, origin: DVec3, dir: DVec3, view: DVec3) {
        let stood = self.stood(handle);
        self.drag_handle(handle, origin, dir, view);
        if let Some(stood) = stood {
            self.carry(stood, matches!(handle, Handle::Slide(_)));
        }
    }

    /// [`State::drag`], of the form being edited alone.
    fn drag_handle(&mut self, handle: Handle, origin: DVec3, dir: DVec3, view: DVec3) {
        // (a size dot taken hold of with Shift scales the whole form: see `scale`)
        if self.uniform.is_some() {
            return self.drag_uniform(origin, dir);
        }
        let place = |state: &State| match handle {
            Handle::Point(i) => state.spec.points.get(i).map(|p| *p + state.grown_out(i)),
            Handle::Pull(i) => state.spec.pulls.get(i).map(|(at, by)| pull_dot(*at, *by)),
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
    pub(super) fn drag_alone(&mut self, handle: Handle, origin: DVec3, dir: DVec3, view: DVec3, up: DVec3) {
        // (a side of a placed brick, along its axis, as a cube's side is)
        if let Handle::Face(side) = handle {
            self.resize_brick(side, origin, dir);
            return;
        }
        // A touch on grass's ground is dragged straight up and down, which
        // changes how far it raises or lowers the ground, or the height it
        // flattens to. Where it is and how far it reaches stay as they are.
        if handle == Handle::Foliage {
            return self.foliage_drag(origin, dir);
        }
        if let (Handle::Pull(i), true) = (handle, self.is_grass()) {
            let Some(&(from, by)) = self.spec.pulls.get(i) else { return };
            // A river's point, a pond's touch or a point of its shore is
            // dragged over the ground, on the lawn's level where its dot
            // is, as a Spline's point is: the river bends through it, the
            // shore comes out or in, the pond moves; and a river stays
            // joined to the pond it runs into (see
            // `brickloft_core::spec::move_touch`). Its depth is the panel's.
            // It is then the touch the panel changes, and its river's line
            // is drawn (see `State::guide_dots`).
            if brickloft_core::spec::is_shaped(by) {
                let level = from.z + self.standing().z;
                if dir.z.abs() < 1e-6 {
                    return;
                }
                let along = (level - origin.z) / dir.z;
                if !(along > 0.0 && along < 4000.0) {
                    return;
                }
                let hit = origin + dir * along - self.standing();
                let limit = self.handle_limit();
                brickloft_core::spec::move_touch(&mut self.spec, i, brickloft_core::DVec2::new(hit.x.clamp(-limit, limit), hit.y.clamp(-limit, limit)));
                self.touched = Some(i);
                return;
            }
            // With Ctrl held it is a stroke: the brush is dragged over
            // the ground, and wherever the cursor has gone 0.4 of the
            // brush's range from the last touch, the same touch is made
            // again there. A flattening stroke keeps the level it began
            // at, as such a tool does. The cursor's place is taken on
            // the level the last touch left its own middle at.
            // (and a touch of the Foliage Brush's tufts is always a stroke: it paints, and has no height to drag)
            if self.lift || brickloft_core::spec::is_tufts(by) {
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
            Handle::Pull(_) | Handle::Foliage => {}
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
}

/// Where a touch of a lawn's ground shows its dot: on the ground as that
/// touch left it at its middle, for a push as high as it pushed; and a
/// river's point, a pond's touch and the points of its shore at the lawn's
/// own level, where the water is, which they are dragged over (see
/// `brickloft_core::spec::move_touch`): their amount is a bed's or a pond's
/// depth, and the dot was down under the water.
pub(crate) fn pull_dot(at: DVec3, by: DVec3) -> DVec3 {
    if brickloft_core::spec::is_shaped(by) { at } else { at + DVec3::Z * by.z }
}
