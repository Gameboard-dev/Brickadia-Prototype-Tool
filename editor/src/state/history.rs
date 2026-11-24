//! Undo and redo: snapshots of the workspace, and opening a save in their place.

use super::*;

impl State {
    /// Add copies of forms to the workspace, standing as they stood with
    /// each other when they were copied, and as a group clear of what is
    /// already there.
    ///
    /// The forms of a group (`Spec::group`: a prefab of several grids) keep
    /// their places with each other exactly: each is moved in the world by
    /// as far as the first was set down, a level one by its place and one
    /// on a grid of its own by its grid's (see `state::group`). A group is
    /// numbered after the groups already here, as its grids are.
    pub fn paste(&mut self, mut forms: Vec<Placed>) {
        let grouped = forms.iter().any(|f| f.0.group != 0);
        // (a level form of a group first where there is one: it is set down in whole units of the world, which its group follows exactly)
        if grouped {
            forms.sort_by_key(|f| on_own_grid(&f.0));
        }
        if forms.is_empty() {
            return;
        }
        // How far the first was moved as it was set down, in units.
        let mut by: Option<[i32; 3]> = None;
        // The grid of the first form pasted becomes the grid being worked
        // on, so that a pasted form joins the forms beside it. (Pasting
        // onto a grid of its own made every paste a separate grid, to be
        // moved and turned apart from what it was pasted next to.) Any
        // further grids in what is pasted stay grids of their own, numbered
        // after the ones already here. A group's level form joins a level
        // grid only: put on a turned one it would be turned, and no longer
        // stand as it stood with the rest of its group.
        let (joined, here) = (forms[0].0.on_grid, (self.spec.on_grid, self.spec.grid, self.spec.grid_at));
        let joins = forms[0].0.group == 0 || (!on_own_grid(&forms[0].0) && !on_own_grid(&self.spec));
        let (after, groups) = (self.next_grid(), self.next_group() - 1);
        for (mut spec, paint, place) in forms {
            if joins && spec.on_grid == joined {
                (spec.on_grid, spec.grid, spec.grid_at) = here;
            } else {
                spec.on_grid += after;
            }
            if spec.group != 0 {
                spec.group += groups;
            }
            // (a form of a group on a grid of its own moves with its grid, by as far in the world, and stays where it is on it)
            let with_grid = spec.group != 0 && on_own_grid(&spec);
            match by {
                // the first is set down beside what is there; the rest keep
                // their distance from it
                None => {
                    let (grid, at) = (spec.grid, spec.grid_at);
                    self.add_form_at(spec, None);
                    let moved = [0, 1, 2].map(|k| self.place[k] - place[k]);
                    if with_grid {
                        self.place = place;
                        self.set_grid(grid, [0, 1, 2].map(|k| at[k] + moved[k] as f64 / 2.0));
                    }
                    by = Some(moved);
                }
                Some(by) if with_grid => {
                    spec.grid_at = [0, 1, 2].map(|k| spec.grid_at[k] + by[k] as f64 / 2.0);
                    self.add_form_at(spec, Some(place));
                }
                Some(by) => self.add_form_at(spec, Some([0, 1, 2].map(|k| place[k] + by[k]))),
            }
            self.paint = paint;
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

    /// Whether the workspace is as `snapshot` holds it: `snapshot() ==
    /// *snapshot`, without copying every form's settings to find out.
    /// `record` asks it every frame and `jobs` every frame plants are
    /// built, and the copy grows with the workspace.
    pub(super) fn is_as(&self, snapshot: &Snapshot) -> bool {
        let Some((first, rest)) = snapshot.split_first() else { return false };
        rest.len() == self.others.len()
            && self.others.iter().zip(rest).all(|(item, (spec, paint, place))| item.place == *place && item.paint == *paint && item.spec == *spec)
            && first.2 == self.place
            && first.1 == self.paint
            && first.0 == self.full_spec()
    }

    pub(super) fn snapshot(&self) -> Snapshot {
        std::iter::once((self.full_spec(), self.paint.clone(), self.place)).chain(self.others.iter().map(|i| (i.spec.clone(), i.paint.clone(), i.place))).collect()
    }

    /// Note the workspace if it has changed since it was last noted, as a
    /// step that can be undone. Called once a frame while nothing is being
    /// dragged, so that a whole drag is one step and not one per pixel.
    pub fn record(&mut self) {
        // (asked without a copy first: this is every frame, and a copy of a
        // landscape's thousand plants' settings was most of a frame's input)
        if self.is_as(&self.noted) {
            return;
        }
        let now = self.snapshot();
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
    pub(super) fn restore(&mut self, snapshot: Snapshot) {
        // The bricks the workspace has now are kept for whichever of the
        // snapshot's forms are the same forms: a form's bricks follow from
        // how it is described, wherever it stands and whatever its grid.
        // Every form was built again, always. Taking back the move of a
        // cube then built the lawn beside it afresh, a second or more for
        // a large one, and so did every change Claude made through MCP,
        // which puts the workspace back whole each time.
        // (but for a form still waiting for its bricks, which has none to keep)
        let most = self.most_cells;
        let mut kept: Vec<(Spec, Arc<Built>, Option<Bounds>)> = std::mem::take(&mut self.others).into_iter().filter(|o| !o.owed).map(|o| (fitted(most, &o.spec), o.built, o.bounds)).collect();
        let mine = fitted(most, &self.full_spec());
        if self.built_from.as_ref() == Some(&mine) && self.problem.is_none() && !self.built.unmeasured {
            kept.push((mine, std::mem::take(&mut self.built), self.bounds));
        }
        // (and the bricks set aside the last time, for a form that comes back: see below)
        kept.append(&mut self.spare);
        // (and where none was built from the form as it is, bricks of it in other colours of glass, coloured anew: so an undo or redo of a
        // change of Period, and a change of it from MCP, which puts the workspace back whole, fit nothing; see `State::recolour`)
        let mut again = |spec: &Spec| -> Option<(Arc<Built>, Option<Bounds>)> {
            let wanted = fitted(most, spec);
            let Some(at) = kept.iter().position(|(from, ..)| *from == wanted) else {
                return kept.iter().find_map(|(from, built, bounds)| built.recoloured(from, &wanted).map(|built| (Arc::new(built), *bounds)));
            };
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
                    return Item { bounds: None, spec, paint, place, built: Default::default(), picked: false, owed: true };
                }
                let (built, bounds) = found.unwrap_or_else(|| {
                    let built = crate::import::built(&fitted(most, &spec)).unwrap_or_default();
                    let bounds = bounds_of(&built);
                    (Arc::new(built), bounds)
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
            (self.built, self.bounds) = (Arc::default(), None);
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
}
