//! Randomize composed behind the window (waves40).
//!
//! A press of Randomize on a lawn 1000 by 800 held the window for 3.2 to
//! 3.7 s of its thread's processor time (4.6 s on the clock, plants34 and
//! waves39): the ground composed (`land::compose`), the lawn's 1.4 million
//! bricks built again, and its plants found (`land::planted`), each on the
//! window's thread. That work is one pure function of the lawn's settings,
//! [`compose`], which the press now runs on a thread of its own
//! ([`State::begin_randomize`]); the window draws the old lawn until it is
//! done, and then puts the landscape in place as the press did
//! ([`State::poll_randomize`], [`State::finish_randomize`]). The other way
//! was to make each of the three quicker; the build alone is a second.
//!
//! [`State::randomize_lawn`] does the same work in one call, here and now,
//! and so is what a press gives: the test
//! `randomize_behind_the_window_is_what_randomize_here_makes` holds them
//! to the same lawn, bricks and plants.

use super::*;
use brickloft_core::grass::land;

/// A lawn composed into a landscape by [`compose`], with its bricks built
/// and its plants found: what [`State::finish_randomize`] puts in place.
pub(super) struct Composed {
    /// the lawn's spec with the landscape's ground (raised ponds, cliffs,
    /// water, and its touches), as it is kept if it cannot be built
    ground: Spec,
    /// what the bricks were built from: the ground, with the foliage and
    /// the landscape's number (which change no brick of the lawn), fitted
    built_of: Spec,
    /// and the box of its bricks (see `State::put_bounded`), the lawn
    /// drawn as the window draws it apart while its plants' join is put
    /// together (see `State::stand_in`), by the paint it was given, and
    /// how far it reached (see `build::reach_of`)
    built: Result<(Built, Option<Bounds>, Part, Option<build::Reach>), BuildError>,
    /// where the lawn stood when it was drawn (its drawing is kept only
    /// if it stands there still)
    drawn_at: [i32; 3],
    /// the plants, each made a form (see `landscape::sown`), or why there are none
    planting: Result<(land::Planting, Vec<landscape::Sown>), String>,
    landscape: land::Landscape,
}

/// The plants that belong on a lawn `lawn` (fitted, see [`fitted`]) of
/// settings `grass` from `seed`, held to `ceiling` reckoned bricks
/// (`State::most_plant_bricks`), or why there are none.
pub(super) fn planting_of(lawn: &Spec, seed: u64, grass: &brickloft_core::grass::Grass, ceiling: f64) -> Result<land::Planting, String> {
    let ground = brickloft_core::spec::lawn_ground(lawn).ok_or("the lawn has no ground")?;
    Ok(land::planted(&ground, seed, land::Density::of(grass), grass.climate, ceiling))
}

/// Randomize's work on the lawn whose spec is `spec` (its facing set) and
/// `full` (as [`State::full_spec`] gives it, the same facing): its ground
/// composed from `seed`, its bricks built (`measured` unless a drag is
/// under way, see `brickloft_core::spec::build_as`) and its plants found,
/// `density` of them, under `most_cells` and `ceiling` (see
/// [`State::most_cells`], `State::most_plant_bricks`). An error is why
/// nothing was made, in the words the press gives.
/// The lawn is drawn too, by `paint` where it stands, `place` (see
/// `Composed::built`).
pub(super) fn compose(mut spec: Spec, mut full: Spec, (paint, place): (Paint, [i32; 3]), seed: u64, density: i32, most_cells: i64, ceiling: f64, measured: bool) -> Result<Composed, String> {
    // (a lawn whose ground cannot be made says why, in the build failure's words: one over "Most cells in one form" was told it was too small, 2026-11-20)
    let lawn = fitted(most_cells, &full);
    let landscape = land::compose(&lawn, seed, Some(spec.grass.facing)).map_err(|e| {
        let failure = Failure::of(&lawn, Some(&e), &e.to_string(), most_cells);
        format!("{} {}", failure.why, failure.what_to_do)
    })?;
    if landscape.pulls.is_empty() {
        return Err("The lawn is too small to make a landscape of".into());
    }
    let set = land::settings(&spec);
    // (`full` is `spec` with the panel's choices: what is set on one is set on both, see `State::full_spec`)
    for s in [&mut spec, &mut full] {
        (s.grass.raised, s.grass.cliffs, s.grass.water) = (set.grass.raised, set.grass.cliffs, set.grass.water);
        // (How deep its rivers and ponds are is River depth's and Pond depth's, which act at once and which Randomize leaves as they are: the
        // user, 2026-11-22, "Pond depth is not purely a Randomization specific setting ... It does still determine the depth of ponds/rivers on
        // randomized landscapes"; land53 had each press pick its own and set the sliders to it. How much grass is Randomize's own to set,
        // about its Grass setting: see `land::cover`.)
        s.grass.coverage = land::cover(&set.grass, seed);
        s.pulls = landscape.pulls.clone();
    }
    let ground = spec.clone();
    // (built with the foliage and the number it is given, which change none of its bricks, so that the next frame does not build it again for them)
    for s in [&mut spec, &mut full] {
        (s.grass.foliage, s.grass.landscape) = (density.clamp(0, 100), seed);
    }
    let built_of = fitted(most_cells, &full);
    let built = brickloft_core::spec::try_build(&built_of, measured, brickloft_core::par::Threads::available()).map(|built| {
        let bounds = bounds_of(&built);
        // (coloured and sorted into tiles on the window's thread, its 1.4 million bricks were some 80 ms of the frame the landscape came in, finish42)
        // (drawn by `full`, the lawn with its Frozen pond, which the build key `built_of` sets as it starts: given that, a Winter lawn's
        // drawing carried the unfrozen water's alpha, matched nothing, and the window coloured the lawn again, some 80 ms; recolour85)
        let part = Part::drawn_apart((&built, &paint, bounds, place, &full), None);
        // (asked here, of the lawn just built, and not of the store when the window puts it in place: see `build::reach_of`)
        let reach = build::reach_of(&built_of);
        (built, bounds, part, reach)
    });
    // (`spec` is the lawn as it is put in place, whose grid, climate and leaves its plants follow)
    let planting = planting_of(&built_of, seed, &spec.grass, ceiling).map(|planting| {
        let plants = landscape::sown(&spec, &planting);
        (planting, plants)
    });
    Ok(Composed { ground, built_of, built, drawn_at: place, planting, landscape })
}

/// A Randomize composing behind the window (see [`State::begin_randomize`]).
#[cfg(not(target_arch = "wasm32"))]
pub(super) struct Composing {
    answer: std::sync::mpsc::Receiver<Result<Composed, String>>,
    pub(super) progress: Arc<Progress>,
    pub(super) began_ms: f64,
    /// the lawn it was begun from, which it must still be when it is done
    /// to be made the landscape: which workspace, the lawn's spec, as
    /// built, and its limit of cells
    from: (u64, Spec, Spec, i64),
    seed: u64,
    /// whether MCP asked for it, and waits for its answer (see
    /// [`State::randomize_done`]); the panel's is told in a toast
    by_claude: bool,
}

impl State {
    /// Why the form being edited cannot be made a landscape, if it cannot.
    fn not_randomizable(&self) -> Option<String> {
        if !self.is_grass() {
            return Some("Randomize makes a landscape of a patch of grass: choose one first".into());
        }
        if self.spec.turned != brickloft_core::shapes::UPRIGHT || self.spec.flip.contains(&true) {
            return Some("A lawn that has been turned or flipped cannot be made a landscape: its ground is no longer under it".into());
        }
        None
    }

    /// The way the lawn's fall faces: the way its last landscape faced, or
    /// else the way the view looks now.
    ///
    /// Its fall faces the view the first press was made in, and every
    /// later press keeps that facing (the user, 2026-11-18): another
    /// landscape is another for the same view, not for wherever the
    /// camera has since been turned. Rounded to 5 degrees, so that a view
    /// a little turned is the same landscape.
    fn facing_now(&self) -> i32 {
        if self.spec.grass.facing >= 0 {
            return self.spec.grass.facing;
        }
        let looking = self.camera_at.1;
        let heading = looking[1].atan2(looking[0]).to_degrees();
        ((heading / 5.0).round() * 5.0).rem_euclid(360.0) as i32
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
    /// bricks and built behind the window, many at once
    /// ([`State::build_owed`]): built here, twenty trees stopped the
    /// window for a second or two.
    ///
    /// All here and now: the panel's press and MCP compose behind the
    /// window ([`State::begin_randomize`]), to the same landscape.
    pub fn randomize_lawn(&mut self, seed: u64, density: i32) -> Result<Made, String> {
        if let Some(why) = self.not_randomizable() {
            return Err(why);
        }
        self.catch_up();
        self.record();
        self.spec.grass.facing = self.facing_now();
        let composed = compose(self.spec.clone(), self.full_spec(), (self.paint.clone(), self.place), seed, density, self.most_cells, self.most_plant_bricks.0, !self.busy)?;
        self.finish_randomize(seed, composed)
    }

    /// Put a landscape [`compose`] made in place on the lawn being edited,
    /// which is still what it was composed from (its facing set): its
    /// ground, its bricks as [`State::rebuild`] puts a build in place, and
    /// its plants. Returns what was made, or why it was not.
    pub(super) fn finish_randomize(&mut self, seed: u64, composed: Composed) -> Result<Made, String> {
        let Composed { ground, built_of, built, drawn_at, planting, landscape } = composed;
        self.spec = ground;
        self.touched = None;
        // (a lawn that cannot be built is built here, to say why as any build here says it: see `fail`)
        if built.is_err() {
            self.rebuild(|| 0.0);
            if let Some(problem) = &self.problem {
                return Err(problem.clone());
            }
        }
        let was = self.spec.grass.landscape;
        (self.spec.grass.foliage, self.spec.grass.landscape) = (built_of.grass.foliage, seed);
        if let Ok(built) = built {
            // As `rebuild` would build it, where it still asks for what was
            // built. (Its build time is left at 0, as the press's own build
            // left it: see `refresh_behind`, which goes by it.)
            self.settle_orders();
            self.show_blend();
            if fitted(self.most_cells, &self.full_spec()) == built_of {
                let (built, bounds, part, reach) = built;
                self.reach_noted(&built_of, reach);
                self.put_bounded(built_of, Ok((built, bounds)), 0.0);
                // (drawn by what the lawn is drawn by now, or else not used: see `State::painted_of`)
                if self.place == drawn_at {
                    self.apart.insert(Arc::as_ptr(&self.built) as usize, (self.built.clone(), Arc::new(part)));
                }
            } else {
                self.rebuild(|| 0.0);
            }
            if let Some(problem) = &self.problem {
                return Err(problem.clone());
            }
        }
        let (plants, replaced) = match self.set_plants(seed, planting) {
            Ok(set) => set,
            Err(why) => {
                self.spec.grass.landscape = was;
                return Err(why);
            }
        };
        self.scene += 1;
        // (for Cancel while its plants are built: see `cancel`)
        self.randomized = Some(self.snapshot());
        Ok(Made { seed, touches: landscape.pulls.len(), ponds: landscape.ponds, fall: landscape.fall, tries: landscape.tries, plants, replaced })
    }

    /// [`State::randomize_lawn`] behind the window: the lawn is composed
    /// and built and its plants found on a thread of its own, with a bar
    /// ("Composing the landscape"), while the window draws the lawn as it
    /// is; [`State::poll_randomize`] puts the landscape in place when it
    /// is done. `by_claude` if MCP asked, which is answered then (see
    /// [`State::randomize_done`]); else the panel is told in a toast. Why
    /// it cannot begin, if it cannot: one is under way already, or the
    /// form being edited is not a lawn that can be made a landscape.
    #[cfg(not(target_arch = "wasm32"))]
    pub fn begin_randomize(&mut self, seed: u64, density: i32, by_claude: bool) -> Result<(), String> {
        if self.composing.is_some() {
            return Err("A Randomize is under way already: it is made the landscape when it is done (get_jobs shows how far it has got), and another can be begun then".into());
        }
        if let Some(why) = self.not_randomizable() {
            return Err(why);
        }
        self.catch_up();
        let from = (self.loaded, self.spec.clone(), self.full_spec(), self.most_cells);
        let facing = self.facing_now();
        let (mut spec, mut full) = (from.1.clone(), from.2.clone());
        (spec.grass.facing, full.grass.facing) = (facing, facing);
        let (most_cells, ceiling, measured, drawn) = (self.most_cells, self.most_plant_bricks.0, !self.busy, (self.paint.clone(), self.place));
        let (answer_to, answer) = std::sync::mpsc::channel();
        let progress = Progress::new();
        let theirs = progress.clone();
        std::thread::spawn(move || {
            // (stopped, it sends nothing: nobody waits for it, see `cancel`)
            if let Ok(composed) = brickloft_core::progress::run(&theirs, || compose(spec, full, drawn, seed, density, most_cells, ceiling, measured)) {
                let _ = answer_to.send(composed);
            }
        });
        self.composing = Some(Composing { answer, progress, began_ms: crate::now_ms(), from, seed, by_claude });
        Ok(())
    }

    /// Whether a Randomize is being composed behind the window.
    pub fn composing(&self) -> bool {
        #[cfg(not(target_arch = "wasm32"))]
        return self.composing.is_some();
        #[cfg(target_arch = "wasm32")]
        false
    }

    /// Put in place the landscape [`State::begin_randomize`] composed, if
    /// it is done. Called once a frame; returns whether it was done. Made
    /// the landscape only if the lawn is still what it was composed from:
    /// changed meanwhile (a touch, a setting, an undo, another workspace),
    /// the change is kept and the Randomize is not, and says so. As
    /// [`State::randomize_lawn`] then: noted for undo, and
    /// [`State::finish_randomize`].
    #[cfg(not(target_arch = "wasm32"))]
    pub fn poll_randomize(&mut self) -> bool {
        let Some(composing) = &self.composing else { return false };
        let result = match composing.answer.try_recv() {
            Ok(result) => result,
            Err(std::sync::mpsc::TryRecvError::Empty) => return false,
            Err(std::sync::mpsc::TryRecvError::Disconnected) => Err("Randomize came to grief composing the landscape, and the lawn is as it was".into()),
        };
        let Some(Composing { from, seed, by_claude, .. }) = self.composing.take() else { return false };
        let result = result.and_then(|composed| {
            if (self.loaded, &self.spec, &self.full_spec(), self.most_cells) != (from.0, &from.1, &from.2, from.3) {
                return Err("The lawn was changed while Randomize composed it, so the change is kept and the lawn was not made a landscape: press Randomize again".into());
            }
            // (its facing is in what was composed: the view's when it was begun, see `facing_now`)
            self.catch_up();
            self.record();
            self.finish_randomize(seed, composed)
        });
        self.randomized_by(by_claude, result);
        true
    }

    /// Tell whoever asked for a Randomize what it made, or why it did not:
    /// MCP by [`State::randomize_done`], the panel in a toast.
    #[cfg(not(target_arch = "wasm32"))]
    pub(super) fn randomized_by(&mut self, by_claude: bool, result: Result<Made, String>) {
        if by_claude {
            self.randomize_done = Some(result);
        } else {
            self.toast = Some((result.map_or_else(|why| why, |made| made.told(self.spec.grass.facing)), None));
        }
        self.scene += 1;
    }

    /// Stop the Randomize being composed, if one is: the lawn is as it was.
    #[cfg(not(target_arch = "wasm32"))]
    pub(super) fn stop_composing(&mut self) -> Option<String> {
        let composing = self.composing.take()?;
        composing.progress.cancel();
        self.randomized_by(composing.by_claude, Err("The Randomize was stopped before the lawn was made a landscape, and the lawn is as it was".into()));
        Some("Stopped the Randomize; the lawn is as it was".into())
    }

    /// The plants that belong on the lawn being edited as its ground now
    /// is, from `seed` (see [`planting_of`]).
    pub(super) fn planting_now(&self, seed: u64) -> Result<land::Planting, String> {
        planting_of(&fitted(self.most_cells, &self.full_spec()), seed, &self.spec.grass, self.most_plant_bricks.0)
    }
}
