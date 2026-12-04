//! Building a form: on this thread or behind the window, the jobs and their cancelling, failures, and the notes a build leaves.

use super::*;

impl State {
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
    pub(super) fn catch_up(&mut self) {
        if let Some(behind) = self.behind.take() {
            behind.progress.cancel();
        }
        // (a change of colour alone is no build owed: see `recolour`)
        self.recolour();
    }

    /// Colour the bricks in hand as the form now asks, where it differs
    /// from what they were built from only in the colours of its glass
    /// (Period, Colours: see `brickloft_core::glass::hue`). Returns whether
    /// it did.
    ///
    /// Built again, a large stained window took 0.5 to 3 seconds for a
    /// change of Period, all of it fitting the same bricks to the same
    /// places (the user, 2026-11-23: "When the edit is a colour change only
    /// it should not require refitting the bricks or rerunning the
    /// algorithm, only recolouring the existing bricks"). The bricks keep
    /// their order and their box, so a join they are part of keeps its
    /// pieces, and only its drawing is made again (see `drawing::DrawnBy`).
    /// Not where the build failed: the bricks in hand are then an earlier
    /// form's, kept to show under the message.
    pub(super) fn recolour(&mut self) -> bool {
        let Some(from) = self.built_from.as_ref().filter(|_| self.problem.is_none()) else { return false };
        let now = fitted(self.most_cells, &self.full_spec());
        if *from == now {
            return false;
        }
        let Some(built) = self.built.recoloured(from, &now) else { return false };
        self.built = Arc::new(built);
        self.built_from = Some(now);
        self.scene += 1;
        self.note_shown();
        true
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
        // (a change of how it is drawn that builds nothing: see `note_look`)
        self.note_look();
        let mut taken = false;
        if let Some(behind) = self.behind.take() {
            match behind.answer.try_recv() {
                Ok(result) => taken = self.take_behind(behind, result, now_ms),
                // still at it: nothing new, though a change of blend is still to be drawn
                Err(std::sync::mpsc::TryRecvError::Empty) => {
                    self.behind = Some(behind);
                    self.show_blend();
                    return false;
                }
                // (a build that came to grief says nothing: the form is built again below)
                Err(std::sync::mpsc::TryRecvError::Disconnected) => {}
            }
        }
        // (a change of colour alone, to the bricks in hand or to those just taken: see `recolour`)
        self.recolour();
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
        self.show_blend();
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
    pub(super) fn take_behind(&mut self, behind: Behind, result: Result<(Built, Option<Reach>), BuildError>, now_ms: impl Fn() -> f64) -> bool {
        let now = fitted(self.most_cells, &self.full_spec());
        // Not for another form than it was begun for; nor where
        // the form has since been built here for what it now is.
        // Otherwise it is put in place even if the form has
        // moved on again: nearer to it than what was there.
        if behind.loaded != self.loaded || (behind.of != now && self.built_from.as_ref() == Some(&now)) {
            return false;
        }
        match result {
            Ok((built, reach)) => {
                self.bounds = bounds_of(&built);
                self.built = Arc::new(built);
                self.problem = None;
                self.reach_noted(&behind.of, reach);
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
    /// (see [`State::reach`]), if the thread that built it has not
    /// ([`State::reach_noted`]). (Not for a build that failed: its lawn was
    /// never made, and asking would make it.)
    pub(super) fn note_reach(&mut self) {
        // Once for each build. `note_shown` is called at every frame in
        // which nothing is new, and a lawn too large to be kept whole
        // (`brickloft_core::grass::kept`, over `MOST_BYTES`: a lawn 1000
        // cells by 800 was until its tiles kept less) was laid out again on the window's thread to be asked,
        // 100 to 130 ms at every frame (docs/performance.md, "Step 0").
        if self.reach_from.as_ref().is_some_and(|(from, fine)| *from == self.built_from && *fine == self.problem.is_none()) {
            return;
        }
        self.reach_from = Some((self.built_from.clone(), self.problem.is_none()));
        self.reach = self.built_from.as_ref().filter(|_| self.problem.is_none()).and_then(reach_of);
    }

    /// Take `reach` as the reach of the build of `of` about to be put in
    /// place without a problem: worked out by [`reach_of`] on the thread
    /// that built it, so that [`State::note_reach`] asks nothing of the
    /// lawn on the window's thread.
    pub(super) fn reach_noted(&mut self, of: &Spec, reach: Option<Reach>) {
        self.reach_from = Some((Some(of.clone()), true));
        self.reach = reach;
    }

    /// Note the form being edited as its bricks show it, if they are of
    /// what it now is: what a Cancel puts it back to (see [`State::cancel`]).
    pub(super) fn note_shown(&mut self) {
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
        #[cfg(not(target_arch = "wasm32"))]
        if let Some(composing) = &self.composing {
            jobs.push(Job { name: "Composing the landscape".into(), began_ms: composing.began_ms, progress: composing.progress.clone(), cancel: Some(Cancel::Plants) });
        }
        if let Some(planting) = &self.planting {
            let left = self.owed();
            let plants = self.others.iter().filter(|item| item.owed).all(|item| item.spec.form == Form::Tree);
            let name = format!("Building the {} ({} of {})", if plants { "plants" } else { "forms" }, (planting.total.saturating_sub(left) + 1).min(planting.total), planting.total);
            // (Cancel stops a Randomize's plants where they are: see `stop_planting`)
            let cancel = self.randomized.as_ref().map(|_| Cancel::Plants);
            jobs.push(Job { name, began_ms: planting.began_ms, progress: planting.progress.clone(), cancel });
        }
        if let Some(search) = &self.search {
            jobs.push(Job { name: "Finding the best fit".into(), began_ms: search.began_ms, progress: search.progress.clone(), cancel: Some(Cancel::Search) });
        }
        #[cfg(not(target_arch = "wasm32"))]
        if let Some(opening) = &self.opening {
            jobs.push(Job { name: format!("Opening {}", opening.file), began_ms: opening.began_ms, progress: opening.progress.clone(), cancel: Some(Cancel::Mesh) });
        }
        // (a picture file for stained glass being read, a second or so for a large photograph: see `State::drop_picture`)
        #[cfg(not(target_arch = "wasm32"))]
        if let Some(picturing) = &self.picturing {
            jobs.push(Job { name: format!("Reading {}", picturing.file), began_ms: picturing.began_ms, progress: picturing.progress.clone(), cancel: None });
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
    /// - The plants a Randomize set down: they stop where they are, the
    ///   ground and the plants built so far kept (see `stop_planting`).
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
                // (one still being composed: nothing of it is in the workspace yet)
                #[cfg(not(target_arch = "wasm32"))]
                if let Some(said) = self.stop_composing() {
                    return Ok(said);
                }
                self.randomized.as_ref().ok_or("no Randomize is being built")?;
                Ok(self.stop_planting())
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
            Cancel::Report | Cancel::Copy | Cancel::World => {
                let at = self.chores.iter().position(|chore| chore.cancel == what).ok_or("nothing of that is being written")?;
                let chore = self.chores.remove(at);
                chore.progress.cancel();
                Ok(format!("Stopped: {}", chore.name.to_lowercase()))
            }
            #[cfg(target_arch = "wasm32")]
            Cancel::Report | Cancel::Copy | Cancel::World => Err("nothing of that is being written".into()),
        }
    }

    /// Forget a change that has been put back: the workspace is now as it
    /// was at the last step noted for undoing, which is taken off again.
    pub(super) fn forget_change(&mut self) {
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
    /// diameter and order, an arch's thinner side and its column's.
    pub fn order_and_width(&self) -> (f64, Option<brickloft_core::pillar::Order>) {
        match self.form {
            Menu::Pillar => (2.0 * self.spec.radius, Some(self.spec.pillar.order)),
            Menu::Arch => (self.spec.thick.min(self.spec.depth as f64), self.spec.legs.and_then(|l| l.column)),
            _ => (0.0, None),
        }
    }

    /// Every note the editor gives where a setting falls back or is held
    /// back, by the name MCP's `get_workspace` tells it under for the form
    /// being edited; the panel shows each under its setting's control with
    /// `panel::note_line`. One list, so that a note added is told to Claude
    /// as it is shown to the player, where each was added to `workspace` by
    /// hand and two (the studs' and the colours') never were.
    pub const NOTES: [(&'static str, fn(&State) -> Option<String>); 14] = [
        ("order_set_because", |s| s.fallback_note().map(str::to_string)),
        ("glass_set_because", |s| s.glass_note().map(str::to_string)),
        ("canvas_set_because", |s| s.canvas_note().map(str::to_string)),
        ("texture_set_because", |s| s.pattern_note().map(str::to_string)),
        ("depth_held_because", State::depth_note),
        ("river_set_because", |s| s.river_note().map(str::to_string)),
        ("shore_set_because", |s| s.shore_note().map(str::to_string)),
        ("water_depth_held_because", |s| s.water_depth_note().map(str::to_string)),
        ("plants_held_because", |s| s.planting_note().map(str::to_string)),
        ("off_studs_because", State::studs_note),
        ("colours_set_because", |s| s.colours_note().map(str::to_string)),
        ("size_set_because", State::size_note),
        ("ivy_set_because", |s| s.ivy_note().map(str::to_string)),
        ("detail_held_because", State::detail_note),
    ];

    /// What a stained form's picture leaves out at its size, and from what
    /// size it has it all: a rose's rings and spokes (see
    /// `brickloft_core::glass::detail_note`). Held back by the size and not
    /// a fallback, so it sets nothing; asked of the form as it is built.
    pub fn detail_note(&self) -> Option<String> {
        self.detail().map(|(note, _)| note)
    }

    /// The longer part of [`State::detail_note`], for its line's tooltip:
    /// the parts a cathedral rose leaves out (see
    /// `brickloft_core::glass::detail_more`).
    pub fn detail_more(&self) -> Option<String> {
        self.detail().and_then(|(_, more)| more)
    }

    /// The note and its tooltip, kept with the form they were said for and
    /// said again only when it changes (see the `detail` field).
    fn detail(&self) -> Option<(String, Option<String>)> {
        self.spec.glass.filter(|g| g.stained())?;
        let spec = self.full_spec();
        let mut kept = self.detail.borrow_mut();
        if let Some((_, said)) = kept.as_ref().filter(|(said_for, _)| *said_for == spec) {
            return said.clone();
        }
        let said = brickloft_core::glass::detail_note(&spec).map(|note| (note, brickloft_core::glass::detail_more(&spec)));
        *kept = Some((spec, said.clone()));
        said
    }

    /// Why the form was built in bricks larger than a microbrick. Every
    /// form is built at single microbricks unless that is refused, and then
    /// at the finest larger size that is not (see
    /// `brickloft_core::spec::build_as`): more cells than Most cells in one
    /// form allows, or for a maze or a hedge more hedge than may be built.
    /// The user's rule (2026-11-19): a fallback says what was built and
    /// why. `None` at single microbricks.
    pub fn size_note(&self) -> Option<String> {
        let size = self.built.grain;
        let hedge = self.form == Menu::Maze || self.spec.hedged();
        (size > 1).then(|| {
            if hedge {
                format!("Built in bricks of {size} microbricks: at 1 microbrick it would be more hedge than may be built. Make it smaller for finer bricks.")
            } else {
                format!("Built in bricks of {size} microbricks: at 1 microbrick it would need more cells than Most cells in one form allows ({}). Raise that, or make the form smaller, for finer bricks.", brickloft_core::spec::grouped(self.most_cells))
            }
        })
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

    /// Why the form's Canvas was set to what is built, where its form has
    /// no flat face for it (see `brickloft_core::canvas::settle`): a ring's
    /// Fill ticked, or the Canvas taken off a band or a round tube. Kept as
    /// a note of glass's is ([`State::glass_note`]), under a key of its own,
    /// so that it goes once the form or its texture changes.
    pub fn canvas_note(&self) -> Option<&str> {
        let key = self.canvas_key();
        self.fallback.as_ref().filter(|(.., said)| said.as_ref() == Some(&key)).map(|(note, ..)| note.as_str())
    }

    /// What a note of glass's was said for: whatever sizes a form's face
    /// and whether it can be glazed (its points, its sizes, filled or a
    /// tube), and its glass's kind and subject, and whether it is a Canvas,
    /// written out. A few dozen characters a frame, where measuring the
    /// face again would build the form's outline.
    pub fn glass_key(&self) -> String {
        let s = &self.spec;
        format!("{:?} {:?} {} {} {:?} {} {} {} {:?} {:?} {}", s.form, s.points, s.radius, s.stretch, s.rise, s.thick, s.depth, s.fill as u8 + 2 * s.tube as u8, s.legs.is_some(), s.glass.map(|g| (g.kind, g.subject)), s.canvas.is_some())
    }

    /// What a note of the Canvas's was said for: as glass's
    /// ([`State::glass_key`]), told apart from it.
    fn canvas_key(&self) -> String {
        format!("canvas {}", self.glass_key())
    }

    /// Why bricks were taken off the form, where it is curved (see
    /// `brickloft_core::pattern::settle`). Kept as a Canvas's note is
    /// ([`State::canvas_note`]), under a key of its own that holds the
    /// form, so that it goes once the form or its texture changes.
    pub fn pattern_note(&self) -> Option<&str> {
        let key = self.pattern_key();
        self.fallback.as_ref().filter(|(.., said)| said.as_ref() == Some(&key)).map(|(note, ..)| note.as_str())
    }

    /// What a note of [`State::pattern_note`] was said for: as glass's
    /// ([`State::glass_key`]), with the form (which glass's leaves to the
    /// spec, never set in the editor's) and its texture, told apart.
    fn pattern_key(&self) -> String {
        format!("pattern {:?} {:?} {}", self.form, self.spec.mosaic.map(|m| m.style), self.glass_key())
    }

    /// Set a pillar's order, or an arch's column, to the order it will be
    /// built as, where the form is too thin for the one chosen, and keep
    /// the reason to show (the user, 2026-11-19). Asked of the form as it
    /// is built, before it is.
    pub fn settle_orders(&mut self) {
        let mut full = self.full_spec();
        let (glass, fill, canvas, mosaic) = (full.glass, full.fill, full.canvas, full.mosaic);
        if let Some(note) = brickloft_core::spec::settle_orders(&mut full) {
            // (a plant's Ivy, unticked where none would be grown: its note is kept with what the plant was, see `State::ivy_note`)
            if full.form == Form::Tree && self.spec.tree.ivy && !full.tree.ivy {
                self.spec.tree.ivy = false;
                self.ivy_note = Some((note, self.ivy_key()));
                return;
            }
            self.spec.pillar = full.pillar;
            self.spec.furniture = full.furniture;
            self.spec.glass = full.glass;
            // (a Canvas taken off a form with no flat face: see `brickloft_core::canvas::settle`)
            self.spec.canvas = full.canvas;
            // (bricks taken off a curved form: see `brickloft_core::pattern::settle`)
            self.spec.mosaic = full.mosaic;
            // (a glazed ring's Fill, ticked, or a Canvas's: see `brickloft_core::glass::settle`)
            self.spec.fill = full.fill;
            // (the column, and a tube's plinth and impost, which it has none of: see `brickloft_core::spec::legs::settle`; not the ground, which the editor keeps)
            if let (Some(legs), Some(settled)) = (&mut self.spec.legs, full.legs) {
                (legs.column, legs.impost, legs.plinth) = (settled.column, settled.impost, settled.plinth);
            }
            let (width, order) = self.order_and_width();
            // (a note of glass's, or of the Canvas's, is kept with what it was said for: see `glass_note` and `canvas_note`)
            let canvased = canvas.is_some() && full.glass == glass && (full.canvas != canvas || full.fill != fill);
            let glassy = if full.mosaic != mosaic { Some(self.pattern_key()) } else if canvased { Some(self.canvas_key()) } else { (full.glass != glass || full.fill != fill).then(|| self.glass_key()) };
            // Its glass or Canvas taken off (a spline that cannot be glazed,
            // a band given a Canvas), the form goes back to the plain colour,
            // as one whose texture is taken off in the panel does, unless the
            // colours are the player's own.
            let glass_colours = ["glass", "stained glass", "canvas"].iter().any(|t| crate::paint::palettes(t).iter().any(|set| self.paint.colours == *set));
            let taken_off = (glass.is_some() && full.glass.is_none()) || (canvas.is_some() && full.canvas.is_none());
            if taken_off && self.paint.mode == crate::paint::Mode::Pattern && glass_colours {
                self.paint = crate::paint::Paint::default();
            }
            // (and bricks taken off a curved form, likewise)
            let brick_colours = crate::paint::palettes("bricks").iter().any(|set| self.paint.colours == *set);
            if mosaic.is_some() && full.mosaic.is_none() && self.paint.mode == crate::paint::Mode::Pattern && brick_colours {
                self.paint = crate::paint::Paint::default();
            }
            self.fallback = Some((note, width, order, glassy));
        }
    }

    /// Say why the form being edited could not be built: in words beside
    /// the slider that made it so, and over the view once the change has
    /// settled (see [`State::settle_failure`]).
    pub(super) fn fail(&mut self, e: BuildError) {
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
        // (the bricks on the form's grid and on grids of its own, a curved wall's segments: see `brickloft_core::curved`)
        let turned = self.built.turned.iter().map(|part| part.bricks.len()).sum::<usize>();
        let all = self.built.bricks.len() + turned;
        let key = (self.built_from.clone(), all, self.built.unmeasured);
        if self.tally.as_ref().is_none_or(|(was, _)| *was != key) {
            // (one pass, each brick counted under its shape)
            let shapes = [Kind::Cube, Kind::Ramp, Kind::Tet, Kind::Cut, Kind::Hip, Kind::Inner, Kind::HalfOuter, Kind::HalfInner, Kind::HalfInnerInv];
            let (mut count, mut special) = ([0usize; 9], 0);
            for b in self.built.bricks.iter().chain(self.built.turned.iter().flat_map(|part| &part.bricks)) {
                if b.is_special() {
                    special += 1;
                } else if let Some(at) = shape_info(b.mask).and_then(|s| shapes.iter().position(|k| *k == s.kind)) {
                    count[at] += 1;
                }
            }
            // (the pole, round and octagonal bricks named only where a form has some: most have none, and a line of noughts says nothing)
            let round = if special > 0 { format!(", {special} poles, round and octagonal bricks") } else { String::new() };
            let grids = if turned > 0 { format!(", on {} grids turned to its curve", self.built.turned.len()) } else { String::new() };
            let line = format!("{all} bricks: {} cubes, {} ramps, {} tetrahedra, {} cut cubes, {} hips, {} inner corners, {} half corners{round}{grids}", count[0], count[1], count[2], count[3], count[4], count[5], count[6] + count[7] + count[8]);
            self.tally = Some((key, line));
        }
        self.tally.as_ref().map_or("", |(_, line)| line.as_str())
    }

    /// [`State::refresh`], less the settling of joined forms.
    pub(super) fn rebuild(&mut self, now_ms: impl Fn() -> f64) -> bool {
        self.settle_orders();
        self.show_blend();
        // (a change of how it is drawn that builds nothing: see `note_look`)
        self.note_look();
        // (the angle of its grid changes nothing about how a form is fitted, nor does what it is joined to)
        let spec = fitted(self.most_cells, &self.full_spec());
        // Built while something was being dragged, a form is left unmeasured
        // (see `brickloft_core::spec::build_as`): once the mouse is let go it is
        // built again, measured this time.
        let owed = self.built.unmeasured && !self.busy;
        // (a change of colour alone: see `recolour`)
        if self.recolour() && !owed {
            return true;
        }
        if self.built_from.as_ref() == Some(&spec) && !owed {
            return false;
        }
        let start = now_ms();
        // (a mesh by way of the one place that remembers the last one built: see `import::built`)
        let result = if spec.form == Form::Imported { crate::import::try_built(&spec) } else { brickloft_core::spec::try_build(&spec, !self.busy, brickloft_core::par::Threads::available()) };
        self.put_built(spec, result, now_ms() - start);
        true
    }

    /// Put a build of the form being edited from `spec` in place: its
    /// bricks, or why there are none, and that it took `ms`.
    pub(super) fn put_built(&mut self, spec: Spec, result: Result<Built, BuildError>, ms: f64) {
        let result = result.map(|built| {
            let bounds = bounds_of(&built);
            (built, bounds)
        });
        self.put_bounded(spec, result, ms);
    }

    /// [`State::put_built`] with the box of the build's bricks worked out
    /// already: on a Randomize's thread, for a lawn of 1.4 million bricks
    /// some 8 ms of the frame it came in (finish42).
    pub(super) fn put_bounded(&mut self, spec: Spec, result: Result<(Built, Option<Bounds>), BuildError>, ms: f64) {
        match result {
            Ok((built, bounds)) => {
                // worked out once per build, not once per frame
                self.bounds = bounds;
                self.built = Arc::new(built);
                self.problem = None;
                self.join_where_touching([0; 3], false);
            }
            // keep showing the last good build under the message
            Err(e) => self.fail(e),
        }
        self.build_ms = ms;
        self.built_from = Some(spec);
        self.note_shown();
    }

    /// A change of blend changes no brick of the form itself, so nothing
    /// is built for it, but the join is other bricks and the view must
    /// draw them.
    pub(super) fn show_blend(&mut self) {
        if self.blend_shown != (self.spec.blend, self.spec.carve) {
            self.blend_shown = (self.spec.blend, self.spec.carve);
            self.scene += 1;
        }
    }
}

/// How far a landscape grew and how deep it is dug, and where each of its
/// points' edge is (see [`State::reach`]); `None` for any other form.
pub(super) type Reach = (f64, f64, Vec<DVec3>);

/// The [`Reach`] of the landscape built from `spec`, asked of the ground
/// its build kept (`brickloft_core::grass::kept`), which costs nothing,
/// or else of its lawn laid out again, a whole build of it.
///
/// Asked on the thread that built it, as soon as it is built (by
/// `build_elsewhere` and Randomize's `compose`), and not on the window's
/// thread when the build is put in place. The store keeps four lawns for
/// the whole program, and a lawn is taken out of it while a thread builds
/// on it, so by the time the window took a build in, another build could
/// have pushed it out or have it out. The window's thread then laid the
/// lawn out again: a landscape 180 by 120 came in a frame of 25 to 60 ms
/// of its thread, where it is 0.1 to 0.3 (meter52, 2026-11-22, with the
/// editor's other tests building lawns beside it).
pub(super) fn reach_of(spec: &Spec) -> Option<Reach> {
    if spec.form != Form::Landscape {
        return None;
    }
    // (and of the ground the build kept, where it is: a lawn too large to keep whole keeps its ground alone, and
    // was laid out again whole to be asked, 150 to 200 ms of the window's thread at every touch of the Blades lawn 1000 by 800)
    let g = brickloft_core::spec::kept_lawn_ground(spec).or_else(|| brickloft_core::spec::lawn(spec).map(|lawn| lawn.ground.clone()))?;
    Some((g.grown(), g.dug(), (0..spec.points.len()).map(|i| edge_from(&spec.points, i, &g)).collect()))
}
