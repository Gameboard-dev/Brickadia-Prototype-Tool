//! Forms that touch: joined, blended, cut out, or pushed clear of each other.

use super::*;
// (only the join on a thread of its own colours its shares there, which a browser has not)
#[cfg(not(target_arch = "wasm32"))]
use super::drawing::Colouring;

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
pub(super) struct Standing {
    pub(super) bricks: Vec<CellBrick>,
    pub(super) cells: std::cell::OnceCell<std::collections::HashSet<[i32; 3]>>,
    /// the box of all its bricks, in cells
    pub(super) low: [i32; 3],
    pub(super) high: [i32; 3],
    pub(super) place: [i32; 3],
}

impl Standing {
    pub(super) fn new(bricks: &[CellBrick], place: [i32; 3]) -> Standing {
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
    pub(super) fn meets(&self, mut cells: impl Iterator<Item = [i32; 3]>, place: [i32; 3]) -> bool {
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
pub(super) fn way_out(mine: &[(Vec<[i32; 3]>, [i32; 3])], taken: &[Standing], by: [i32; 3]) -> Option<[i32; 3]> {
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
pub(super) fn lots<'a>(built: &'a Built, spec: &Spec, place: [i32; 3]) -> Vec<(std::borrow::Cow<'a, [CellBrick]>, [i32; 3])> {
    if spec.form != Form::Bricks {
        return vec![(std::borrow::Cow::Borrowed(&built.bricks[..]), place)];
    }
    let mut by_odd: std::collections::BTreeMap<[i32; 3], Vec<CellBrick>> = std::collections::BTreeMap::new();
    for b in spec.bricks.iter() {
        by_odd.entry(b.odd()).or_default().push(b.cell());
    }
    by_odd.into_iter().map(|(odd, bricks)| (std::borrow::Cow::Owned(bricks), [0, 1, 2].map(|k| place[k] + odd[k]))).collect()
}

/// Whether bricks `a`, of a form standing at `a_at` (in units) whose
/// cells fill the box `a_box`, share any room with bricks `b` at `b_at`
/// filling `b_box`: what [`Standing::meets`] answers for `b`'s cells,
/// looked for only where the two boxes overlap.
///
/// `Standing` lists every cell of the form it holds once anything comes
/// inside its box. For a lawn 1000 by 800, which a landscape puts in
/// place with another form standing on it, that was 4.8 million cells
/// hashed in the frame the landscape came, 1.3 s of it (finish42). Here
/// each form's bricks are only tested against the shared box, and the
/// cells listed are those of `a` inside it, as many as the smaller form
/// has at most.
pub(super) fn overlap(a: &[CellBrick], a_box: Option<Bounds>, a_at: [i32; 3], b: &[CellBrick], b_box: Option<Bounds>, b_at: [i32; 3]) -> bool {
    let (Some(a_box), Some(b_box)) = (a_box, b_box) else { return false };
    // (the box both fill, in units: a cell `c` of a form at `p` is the units 2c + p to 2c + p + 2)
    let low = [0, 1, 2].map(|k| (2 * a_box.0[k] + a_at[k]).max(2 * b_box.0[k] + b_at[k]));
    let high = [0, 1, 2].map(|k| (2 * a_box.1[k] + a_at[k]).min(2 * b_box.1[k] + b_at[k]));
    if (0..3).any(|k| low[k] >= high[k]) {
        return false;
    }
    // (a brick's cells that reach into the shared box, along each axis: from the first whose far side is past `low`, to the last whose near side is before `high`)
    let within = |brick: &CellBrick, at: [i32; 3]| -> Option<[std::ops::Range<i32>; 3]> {
        // (most of a lawn's bricks lie wholly outside it, told by their box before their cells are reckoned)
        if (0..3).any(|k| 2 * brick.min[k] + at[k] >= high[k] || 2 * (brick.min[k] + brick.ext[k]) + at[k] <= low[k]) {
            return None;
        }
        let span = [0, 1, 2].map(|k| ((low[k] - at[k] - 2).div_euclid(2) + 1).max(brick.min[k])..(high[k] - at[k] + 1).div_euclid(2).min(brick.min[k] + brick.ext[k]));
        span.iter().all(|r| !r.is_empty()).then_some(span)
    };
    let mut mine = std::collections::HashSet::new();
    for brick in a {
        if let Some([x, y, z]) = within(brick, a_at) {
            for cz in z {
                for cy in y.clone() {
                    mine.extend(x.clone().map(|cx| [cx, cy, cz]));
                }
            }
        }
    }
    if mine.is_empty() {
        return false;
    }
    // (each cell of `b` in it, as `Standing::meets` looks: in `a`'s cells, an odd unit off lying across two along that axis)
    let off = [0, 1, 2].map(|k| b_at[k] - a_at[k]);
    b.iter().filter_map(|brick| within(brick, b_at)).any(|[x, y, z]| {
        z.clone().any(|cz| {
            y.clone().any(|cy| {
                x.clone().any(|cx| {
                    let units = [2 * cx + off[0], 2 * cy + off[1], 2 * cz + off[2]];
                    let (first, more) = (units.map(|u| u.div_euclid(2)), units.map(|u| u.rem_euclid(2)));
                    (0..=more[2]).any(|dz| (0..=more[1]).any(|dy| (0..=more[0]).any(|dx| mine.contains(&[first[0] + dx, first[1] + dy, first[2] + dz]))))
                })
            })
        })
    })
}

/// Every cell in the boxes of some bricks.
pub(super) fn cells_of(bricks: &[CellBrick]) -> impl Iterator<Item = [i32; 3]> + '_ {
    bricks.iter().flat_map(|b| {
        let (min, ext) = (b.min, b.ext);
        (0..ext[2]).flat_map(move |z| (0..ext[1]).flat_map(move |y| (0..ext[0]).map(move |x| [min[0] + x, min[1] + y, min[2] + z])))
    })
}

impl State {
    /// Where the form being edited ends up if moved by `by` units: there, if
    /// that is clear of the other forms, or else the nearest place straight
    /// up or straight out to one side that is. `None` if there is none.
    ///
    /// Two forms may not overlap: the game refuses a brick whose box
    /// overlaps another's, so forms pushed into each other would be sent
    /// with pieces missing. Clear is judged by each brick's box, as the game
    /// judges it. The way out is up or sideways and never down, so that a
    /// form dragged onto another comes to rest on top of it.
    pub(super) fn clear_of_others(&self, by: [i32; 3]) -> Option<[i32; 3]> {
        self.clear_of(by, |_| true)
    }

    /// [`State::clear_of_others`], of the others `counts` says count.
    /// Without Ctrl a form moved into others is joined to them, but a
    /// Bricks form joins nothing (the user, 2026-11-18): a form moved into
    /// one stops on top of it or beside it as it would with Ctrl, and a
    /// Bricks form moved stops so against every form.
    pub(super) fn clear_of(&self, by: [i32; 3], counts: impl Fn(&Item) -> bool) -> Option<[i32; 3]> {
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
    pub fn join_where_touching(&mut self, lean: [i32; 3], moved: bool) {
        // (placed bricks join nothing, and nothing joins them)
        if self.others.is_empty() || self.is_bricks() {
            return;
        }
        // (within the box each pair shares, see `overlap`: a landscape's lawn put in place listed its 4.8 million cells)
        let met: Vec<bool> = self.others.iter().filter(|o| self.in_my_way(&o.spec) && !State::is_placed(o) && overlap(&self.built.bricks, self.bounds, self.place, &o.built.bricks, o.bounds, o.place)).map(|o| o.spec.blend.is_some()).collect();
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
    pub(super) fn settle_joins(&mut self, lean: [i32; 3]) -> bool {
        let count = 1 + self.others.len();
        if (0..count).all(|n| if n == 0 { self.spec.blend.is_none() } else { self.others[n - 1].spec.blend.is_none() }) {
            return false;
        }
        // (one at a time, each from where the ones before it now stand: the
        // list is made once and each settled place written into it, not
        // made afresh for each member, which with a landscape's 770 plants
        // was 770 lists of 771 every frame, ~12 ms; `settled` reads only
        // the places, so the result is the same)
        let places: Vec<[i32; 3]> = {
            let mut members: Vec<Member> = std::iter::once((&self.spec, &*self.built, self.place)).chain(self.others.iter().map(|o| (&o.spec, &*o.built, o.place))).map(|(spec, built, place)| Member { spec, built, place, grid: join_grid(spec) }).collect();
            for n in 0..count {
                members[n].place = brickloft_core::blend::settled(&members, n, if n == 0 { lean } else { [0; 3] });
            }
            members.iter().map(|m| m.place).collect()
        };
        let mut moved = false;
        for (n, to) in places.into_iter().enumerate() {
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
    pub(super) fn union_elsewhere(&self, key: &[JoinKey], members: &[Member], fitted: &[usize], colouring: impl FnOnce() -> Vec<Colouring>, patience_ms: f64) -> Option<Joined> {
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
                    Some(super::painting::parts(brickloft_core::blend::union(members), members.len()))
                }
            };
        }
        // a join of other forms, or none: this one begun in its place
        if let Some(old) = joining.take() {
            old.progress.cancel();
        }
        // (every form's bricks shared and not copied: `Item::built`, `State::built`)
        let owned: Vec<(Spec, Arc<Built>, [i32; 3], u32)> = members.iter().zip(fitted).map(|(m, &n)| {
            let built = if n == 0 { self.built.clone() } else { self.others[n - 1].built.clone() };
            debug_assert!(std::ptr::eq(&*built, m.built), "the members are the forms in order");
            (m.spec.clone(), built, m.place, m.grid)
        }).collect();
        let (answer_to, answer) = std::sync::mpsc::channel();
        let progress = Progress::new();
        let theirs = progress.clone();
        let colouring = colouring();
        std::thread::spawn(move || {
            let members: Vec<Member> = owned.iter().map(|(spec, built, place, grid)| Member { spec, built: &**built, place: *place, grid: *grid }).collect();
            let start = crate::now_ms();
            if let Ok(pieces) = brickloft_core::progress::run(&theirs, || brickloft_core::blend::union(&members)) {
                // (and what is left of the cut bricks coloured and joined up, here and not in the frame the join comes in: see `loose_joined`)
                let mut parts = super::painting::parts(pieces, members.len());
                for (part, (m, (by, _))) in parts.iter_mut().zip(members.iter().zip(&colouring)) {
                    part.loose = Some(((by.paint.clone(), by.bounds, by.glass, by.panes), loose_joined((m.built, &by.paint, by.bounds, m.place, m.spec), part.pieces.iter())));
                }
                // (and each form's bricks coloured and sorted into tiles, but where its share is as it was in the last join: see `drawing`)
                let drawings = brickloft_core::par::Threads::available().map(parts.len(), 4, |n| super::drawing::drawn(&parts[n], &members[n], &colouring[n]));
                for (part, drawing) in parts.iter_mut().zip(drawings) {
                    part.drawing = Some(drawing);
                }
                crate::timing::note("join", crate::now_ms() - start);
                let _ = answer_to.send(parts);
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
}
