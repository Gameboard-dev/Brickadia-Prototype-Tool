//! Best fit: the search for the settings that fit a form best, a step at a time.

use super::*;

/// A best-fit search under way (see [`State::snap_best`]).
pub(super) struct Search {
    /// the numbers it may change, and how many times over it goes through them
    pub(super) tunables: Vec<Tune>,
    pub(super) rounds: usize,
    /// where it has got to: the round, the number, and the value of it to try next
    pub(super) round: usize,
    pub(super) which: usize,
    pub(super) step: usize,
    /// the misfit it began with, once measured, and the least found so far
    pub(super) start: Option<f64>,
    pub(super) best: f64,
    /// the settings each value is tried from, and the whole spec they make
    pub(super) at: Spec,
    pub(super) full: Spec,
    /// the best settings found for the number being tried, if any beat `best`
    pub(super) choice: Option<Spec>,
    /// whether this round has changed anything
    pub(super) improved: bool,
    /// builds done, and the most there can be: it may well end sooner, when
    /// a round changes nothing
    pub(super) done: usize,
    pub(super) total: usize,
    /// whether a frame has been drawn since it was begun
    pub(super) waited: bool,
    /// its progress bar (see [`State::jobs`]), and when it began by the editor's clock
    pub(super) progress: Arc<Progress>,
    pub(super) began_ms: f64,
}

/// One number the best-fit search may change.
#[derive(Clone, Copy)]
pub(super) enum Tune {
    /// a point (by index) along an axis
    Point(usize, usize),
    Radius,
    Rise,
}

impl State {
    /// A number the best-fit search may change: one coordinate of a point,
    /// the radius, or an arch's rise.
    pub(super) fn tunable(&self, only: Option<Handle>) -> Vec<Tune> {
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

    pub(super) fn tune(&mut self, what: Tune, by: f64) {
        match what {
            Tune::Point(i, axis) => self.spec.points[i][axis] += by,
            Tune::Radius => self.spec.radius = (self.spec.radius + by).clamp(0.5, self.handle_limit()),
            Tune::Rise => self.spec.rise = Some((self.arch_rise() + by).clamp(0.5, self.handle_limit())),
        }
    }

    /// How badly the current settings fit: the discrepancy as a share of the
    /// form's own volume. `None` if they do not build at all.
    pub(super) fn misfit(&self) -> Option<f64> {
        let built = build(&fitted(self.most_cells, &self.full_spec())).ok()?;
        (built.solid > 0.0 && !built.bricks.is_empty()).then(|| built.error / built.solid)
    }

    pub fn snap_best(&mut self, only: Option<Handle>) {
        let tunables = self.tunable(only);
        // a slow form gets one round, to be done in reasonable time
        let rounds = if self.build_ms > 60.0 { 1 } else { 3 };
        let tries: usize = tunables.iter().map(|t| self.steps(*t).len()).sum();
        self.search = Some(Search { tunables, rounds, round: 0, which: 0, step: 0, start: None, best: 0.0, at: self.spec.clone(), full: self.full_spec(), choice: None, improved: false, done: 0, total: 1 + rounds * tries, waited: false, progress: Progress::new(), began_ms: crate::now_ms() });
    }

    /// The amounts the search tries adding to one of its numbers.
    pub(super) fn steps(&self, what: Tune) -> &'static [f64] {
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
    pub(super) fn search_step(&mut self) -> bool {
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
}
