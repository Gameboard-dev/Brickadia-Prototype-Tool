//! How far a long piece of work has got, for a progress bar, and a way to
//! stop it part of the way through.
//!
//! The user asked (2026-11-18): "Any operation that could be expensive
//! should bring up a progress bar." A build is the expensive operation
//! here, and most of its time is spent in a few loops shared out over
//! threads by [`crate::par`]. So the measuring is done there, once: each
//! piece of work a thread finishes moves the bar on, and a build's few
//! stages (shaping, fitting, measuring) each have their share of the bar
//! ([`part`]). Nothing else in a fitter needs to know about progress.
//!
//! # Handed down without being passed
//!
//! What a build reports to is set for the thread the build runs on, for
//! as long as [`run`] runs, and [`crate::par`] sets it again on each
//! thread it starts. The alternative, a reporter passed as an argument as
//! [`crate::par::Threads`] is, would add one argument to every function
//! between a build's start and its loops: dozens of functions in the
//! fitters, the trees, the meshes and the joins, for what is not part of
//! what any of them computes. A value set for a thread is what the
//! standard library offers for that
//! (<https://doc.rust-lang.org/std/macro.thread_local.html>). Reading it
//! costs a few nanoseconds, and it is read once a piece of shared-out
//! work, which is about half a millisecond of work or more (see `least` in
//! [`crate::par::Threads::map_ranges`]): never inside a loop over cells.
//!
//! # Results do not change
//!
//! Reporting reads nothing a build computes and writes nothing it reads,
//! so a build with a reporter makes the same bricks as one without (the
//! test `a_build_reports_without_changing_a_brick` below). The bar
//! itself is one number that only goes up ([`Progress::fraction`]),
//! written with `fetch_max`, so the threads need no lock between them
//! (<https://doc.rust-lang.org/std/sync/atomic/struct.AtomicU32.html#method.fetch_max>).
//!
//! # Stopping
//!
//! [`Progress::cancel`] asks the work to stop. Each thread looks at the
//! request before it takes its next piece of work and, if it is set,
//! unwinds out of the build with [`Cancelled`] as its payload, by
//! [`std::panic::resume_unwind`]. That is a panic that does not run the
//! panic hook (<https://doc.rust-lang.org/std/panic/fn.resume_unwind.html>),
//! so no message is printed and the editor's crash file is not written;
//! [`run`] catches it and returns `Err(Cancelled)`. The alternative, a
//! `Result` returned from every loop that might be stopped, is those
//! dozens of functions again, each with a new way to fail. Unwinding drops
//! what a build had made so far, and a build holds nothing shared that
//! could be left half changed: the few tables kept between builds are
//! filled whole or not at all (see `grass::kept`, and the shapes' samples
//! in `blend::stretch`).
//!
//! The browser has no threads to cancel from, so there nothing is ever
//! cancelled and nothing unwinds.

use std::cell::RefCell;
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU8, Ordering};
use std::sync::Arc;

/// The bar's whole, in steps: a fraction is kept as a whole number of
/// millionths, which an atomic integer holds and compares in one step.
const WHOLE: u32 = 1_000_000;

/// What a piece of work is doing, to be named beside its bar.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum Stage {
    /// nothing reported yet
    Starting,
    /// making the solid to fit: growing a tree, standing a mesh, laying out a curve
    Shaping,
    /// fitting bricks to it
    Fitting,
    /// measuring the bricks against the form
    Measuring,
    /// laying a texture's tiles on its faces
    Patterning,
    /// giving each brick its colour: a tree's bark, leaves and flowers
    Colouring,
    /// joining forms on one grid
    Joining,
    /// reading a file
    Reading,
    /// writing a file
    Writing,
}

impl Stage {
    const ALL: [Stage; 9] = [Stage::Starting, Stage::Shaping, Stage::Fitting, Stage::Measuring, Stage::Patterning, Stage::Colouring, Stage::Joining, Stage::Reading, Stage::Writing];

    /// The stage in words, for beside the bar ("Building the oak: fitting").
    pub fn word(self) -> &'static str {
        match self {
            Stage::Starting => "starting",
            Stage::Shaping => "shaping",
            Stage::Fitting => "fitting",
            Stage::Measuring => "measuring",
            Stage::Patterning => "texturing",
            Stage::Colouring => "colouring",
            Stage::Joining => "joining",
            Stage::Reading => "reading",
            Stage::Writing => "writing",
        }
    }
}

/// The work's answer when it was asked to stop part of the way through.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Cancelled;

/// How far one piece of work has got, shared between the threads doing
/// it and whoever shows its bar.
#[derive(Debug, Default)]
pub struct Progress {
    /// how far, in millionths of the whole; never goes down
    done: AtomicU32,
    /// whether any amount has been reported: until one has, how far the
    /// work has got is not known, and its bar is drawn moving, not filling
    measured: AtomicBool,
    /// what it is doing, a [`Stage`] by its number
    stage: AtomicU8,
    /// asked to stop
    stop: AtomicBool,
}

impl Progress {
    pub fn new() -> Arc<Progress> {
        Arc::new(Progress::default())
    }

    /// How far it has got, from 0 to 1; `None` while nothing has been
    /// measured, which a bar shows as moving back and forth.
    pub fn fraction(&self) -> Option<f32> {
        self.measured.load(Ordering::Relaxed).then(|| self.done.load(Ordering::Relaxed) as f32 / WHOLE as f32)
    }

    /// Say that it has got `fraction` of the way, if that is further than
    /// it had: the bar never goes back.
    pub fn reach(&self, fraction: f64) {
        let steps = (fraction.clamp(0.0, 1.0) * WHOLE as f64) as u32;
        self.done.fetch_max(steps, Ordering::Relaxed);
        self.measured.store(true, Ordering::Relaxed);
    }

    pub fn stage(&self) -> Stage {
        Stage::ALL.get(self.stage.load(Ordering::Relaxed) as usize).copied().unwrap_or(Stage::Starting)
    }

    pub fn set_stage(&self, stage: Stage) {
        self.stage.store(stage as u8, Ordering::Relaxed);
    }

    /// Ask the work to stop. It stops at the next piece of work it would
    /// have taken, which is a millisecond or so away.
    pub fn cancel(&self) {
        self.stop.store(true, Ordering::Relaxed);
    }

    pub fn cancelled(&self) -> bool {
        self.stop.load(Ordering::Relaxed)
    }
}

/// The share of a [`Progress`] the work on this thread reports into.
#[derive(Clone, Debug)]
pub(crate) struct Span {
    progress: Arc<Progress>,
    from: f64,
    to: f64,
    /// Reports nothing, and only stops when asked: set on the threads
    /// [`crate::par`] starts, whose own shared-out work would otherwise
    /// move the bar for the whole span from inside one piece of it.
    quiet: bool,
}

impl Span {
    /// `fraction` of the way through this span.
    pub(crate) fn reach(&self, fraction: f64) {
        if !self.quiet {
            self.progress.reach(self.from + (self.to - self.from) * fraction.clamp(0.0, 1.0));
        }
    }

    /// Unwind out of the work if it has been asked to stop.
    pub(crate) fn check(&self) {
        if self.progress.cancelled() {
            std::panic::resume_unwind(Box::new(Cancelled));
        }
    }

    /// The same span, reporting nothing.
    // (for the threads `par` starts, which the browser has none of)
    #[cfg_attr(target_arch = "wasm32", allow(dead_code))]
    pub(crate) fn quiet(&self) -> Span {
        Span { quiet: true, ..self.clone() }
    }
}

thread_local! {
    static NOW: RefCell<Option<Span>> = const { RefCell::new(None) };
}

/// The span this thread reports into, if any.
pub(crate) fn current() -> Option<Span> {
    NOW.with(|now| now.borrow().clone())
}

/// A span set for this thread, which puts the one before back when it
/// is dropped: at the end of a [`part`], at the end of the block a
/// [`begin`] was called in, and as the work unwinds if it is cancelled.
#[must_use = "the part ends when this is dropped"]
pub struct Part(Option<Span>);

impl Drop for Part {
    fn drop(&mut self) {
        let before = self.0.take();
        NOW.with(|now| *now.borrow_mut() = before);
    }
}

impl Part {
    /// End this part and begin the next, from `from` to `to` of the span
    /// this one was a part of: for a function that goes through its
    /// stages one after another (see `mesh::scan`).
    pub fn then(self, from: f64, to: f64, stage: Stage) -> Part {
        drop(self);
        begin(from, to, stage)
    }
}

fn set(span: Option<Span>) -> Part {
    Part(NOW.with(|now| std::mem::replace(&mut *now.borrow_mut(), span)))
}

/// `work` with `span` as this thread's span, and the one before put back
/// afterwards, however `work` ends.
pub(crate) fn within<R>(span: Option<Span>, work: impl FnOnce() -> R) -> R {
    let _back = set(span);
    work()
}

/// Do `work`, reporting into `progress`; `Err(Cancelled)` if it was asked
/// to stop before it was done. Any other panic in it is passed on as it
/// was. Its bar is full once it is done.
pub fn run<R>(progress: &Arc<Progress>, work: impl FnOnce() -> R) -> Result<R, Cancelled> {
    let span = Span { progress: progress.clone(), from: 0.0, to: 1.0, quiet: false };
    // (`AssertUnwindSafe`: what the work had made is dropped on the way out, and nothing it shares is left half changed: see the top of this file)
    match std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| within(Some(span), work))) {
        Ok(done) => {
            progress.reach(1.0);
            Ok(done)
        }
        Err(payload) if payload.is::<Cancelled>() => Err(Cancelled),
        Err(payload) => std::panic::resume_unwind(payload),
    }
}

/// Do `work` as the share of the current span from `from` to `to` (each
/// from 0 to 1), named `stage`. Where nothing is reported to, this is
/// `work()` and nothing else.
///
/// The bar is moved to `from` as the part begins, and on from there only
/// by what `work` reports. It is not moved to `to` as the part ends: a
/// part that turned out to have nothing to do (a form that is not glazed,
/// asked whether it is) filled its whole share in a moment, and the bar
/// then stood still through the work after it. The next part, or the end
/// of [`run`], moves it on.
///
/// The shares are set by whoever knows how long each stage of a build
/// takes beside the others: measured, not worked out (see `spec::build_at`
/// and docs/performance.md, "Progress").
pub fn part<R>(from: f64, to: f64, stage: Stage, work: impl FnOnce() -> R) -> R {
    let _part = begin(from, to, stage);
    work()
}

/// [`part`] for the rest of the block it is called in, for a stretch of
/// code too long to put in a closure: the part ends where what this
/// returns is dropped.
pub fn begin(from: f64, to: f64, stage: Stage) -> Part {
    let Some(outer) = current() else { return set(None) };
    outer.check();
    let width = outer.to - outer.from;
    let span = Span { from: outer.from + width * from, to: outer.from + width * to, ..outer };
    if !span.quiet {
        span.progress.set_stage(stage);
    }
    span.reach(0.0);
    set(Some(span))
}

/// Say that `done` of `of` equal pieces of the current span are done,
/// and stop if asked to. For work on one thread that has a count of its
/// own (rows of a file, tiles of a lawn); work shared out by
/// [`crate::par`] is counted there.
pub fn reached(done: usize, of: usize) {
    // (borrowed, not copied: a copy of the span is a count kept on the shared `Progress`, changed twice)
    NOW.with(|now| {
        if let Some(span) = now.borrow().as_ref() {
            span.check();
            span.reach(done as f64 / of.max(1) as f64);
        }
    });
}

/// Stop if asked to; nothing else. For a long loop that has no count.
pub fn check() {
    NOW.with(|now| {
        if let Some(span) = now.borrow().as_ref() {
            span.check();
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn progress_goes_from_nothing_to_whole_and_never_back() {
        let progress = Progress::new();
        assert_eq!(progress.fraction(), None, "nothing measured yet");
        let seen = run(&progress, || {
            let mut seen = Vec::new();
            part(0.0, 0.5, Stage::Shaping, || {
                for k in 0..=4 {
                    reached(k, 4);
                    seen.push(progress.fraction().unwrap());
                }
            });
            assert_eq!(progress.stage(), Stage::Shaping);
            part(0.5, 1.0, Stage::Fitting, || {
                // (a count that goes back, as two loops one after the other would, does not take the bar back)
                for k in [3, 1, 4] {
                    reached(k, 4);
                    seen.push(progress.fraction().unwrap());
                }
            });
            seen
        })
        .unwrap();
        assert_eq!(seen, vec![0.0, 0.125, 0.25, 0.375, 0.5, 0.875, 0.875, 1.0]);
        assert_eq!(progress.fraction(), Some(1.0));
        assert_eq!(progress.stage(), Stage::Fitting);
        // and nothing is left set on the thread
        assert!(current().is_none());
    }

    #[test]
    fn a_cancelled_run_stops_at_its_next_check_and_says_so() {
        let progress = Progress::new();
        let mut after = 0;
        let answer = run(&progress, || {
            for k in 0..10 {
                if k == 3 {
                    progress.cancel();
                }
                reached(k, 10);
                after = k;
            }
        });
        assert_eq!((answer, after), (Err(Cancelled), 2));
        assert!(current().is_none(), "the span was put back as the work unwound");
        // any other panic is passed on as it was
        let other = std::panic::catch_unwind(|| run(&Progress::new(), || panic!("something else")));
        assert!(other.is_err());
    }

    /// Large enough forms of each kind that is built differently: fitted
    /// cell by cell (a tree, a thin shell), laid out and measured (a
    /// sphere, at a brick size chosen for it), turned (a bell), laid out
    /// with no fitting (a lawn, a maze), patterned, and a mesh.
    fn forms() -> Vec<(&'static str, crate::spec::Spec)> {
        use crate::spec::{Form, Spec};
        use crate::DVec3;
        let at = DVec3::splat(0.5);
        let tree = |kind: crate::tree::Kind| {
            let (height, spread) = crate::tree::Tree::usual_size(kind);
            Spec { form: Form::Tree, points: vec![at], radius: spread, rise: Some(height), tree: crate::tree::Tree { seed: 3, ..crate::tree::Tree::of(kind) }, ..Spec::default() }
        };
        let sphere = Spec { form: Form::Sphere, points: vec![at], radius: 30.0, fill: true, ..Spec::default() };
        let mosaic = crate::pattern::Mosaic { style: 4, size: 2, bevel: false, border: 1, seed: 5, mortar: true, sunk: false, stagger: 50, upright: false, horizontal_stagger: false, vertical_stagger: false, uneven: [40, 30] };
        let mesh = std::sync::Arc::new(crate::mesh::made::house());
        vec![
            ("oak", tree(crate::tree::Kind::Oak)),
            ("pine", tree(crate::tree::Kind::Pine)),
            ("sphere, brick size chosen", Spec { ..sphere.clone() }),
            ("thin hollow sphere", Spec { fill: false, thick: 2.0, ..sphere.clone() }),
            ("bell", Spec { form: Form::Revolve, points: vec![DVec3::new(0.5, 0.5, 40.5), DVec3::new(24.5, 0.5, 12.5), DVec3::new(34.5, 0.5, 22.5)], thick: 4.0, ..Spec::default() }),
            ("lawn", Spec { form: Form::Landscape, points: vec![at], radius: 40.0, rise: Some(20.0), stretch: DVec3::new(2.0, 1.0, 1.0), ..Spec::default() }),
            ("hedge maze", Spec { form: Form::Maze, points: vec![at], radius: 50.0, thick: 4.0, rise: Some(12.0), maze: crate::maze::Maze { rings: 3, hedge: true, ..crate::maze::Maze::default() }, ..Spec::default() }),
            ("cobblestone disc", Spec { form: Form::Circle, points: vec![at], radius: 30.0, fill: true, depth: 3, mosaic: Some(mosaic), ..Spec::default() }),
            ("mesh", Spec { form: Form::Imported, points: vec![at], radius: 24.0, fill: true, import: crate::mesh::Import { mesh: Some(mesh), ..crate::mesh::Import::default() }, ..Spec::default() }),
        ]
    }

    #[test]
    fn a_build_reports_without_changing_a_brick() {
        use crate::par::Threads;
        use crate::spec::build_with;
        let mut bricks = 0;
        for (name, spec) in forms() {
            // (three threads, forced, so that the shared-out work reports piece by piece even on forms this small)
            for threads in [Threads::ONE, Threads::forced(3)] {
                let plain = build_with(&spec, true, threads).unwrap_or_else(|e| panic!("{name}: {e}"));
                let progress = Progress::new();
                let reported = run(&progress, || build_with(&spec, true, threads)).unwrap().unwrap();
                assert!(plain.bricks == reported.bricks && plain.shades == reported.shades && plain.solid == reported.solid && plain.error == reported.error, "{name}: the bricks differ with a progress bar");
                assert_eq!(progress.fraction(), Some(1.0), "{name}: the bar was not full at the end");
                bricks += plain.bricks.len();
            }
        }
        assert!(bricks > 50_000, "{bricks}");
    }

    #[test]
    fn a_build_moves_its_bar_on_as_it_goes() {
        // The bar's amount, read from another thread as the build runs,
        // only goes up, and is somewhere between nothing and full on the
        // way: a bar that sat empty and then filled at the end would pass
        // the test above.
        let (_, oak) = forms().remove(0);
        let progress = Progress::new();
        let watched = progress.clone();
        let watcher = std::thread::spawn(move || {
            let mut seen = Vec::new();
            while watched.fraction() != Some(1.0) {
                seen.extend(watched.fraction());
                std::thread::yield_now();
            }
            seen
        });
        run(&progress, || crate::spec::build_with(&oak, true, crate::par::Threads::forced(4))).unwrap().unwrap();
        let seen = watcher.join().unwrap();
        assert!(seen.windows(2).all(|pair| pair[0] <= pair[1]), "the bar went back");
        assert!(seen.iter().any(|f| *f > 0.1 && *f < 0.9), "the bar did not move between empty and full: {:?}", seen.iter().step_by(seen.len() / 20 + 1).collect::<Vec<_>>());
    }

    #[test]
    fn a_cancelled_build_stops_and_leaves_nothing_behind_it() {
        let (_, oak) = forms().remove(0);
        let threads = crate::par::Threads::forced(4);
        let whole = crate::spec::build_with(&oak, true, threads).unwrap();
        // asked to stop before it starts: it stops at the first place it looks
        let progress = Progress::new();
        progress.cancel();
        assert_eq!(run(&progress, || crate::spec::build_with(&oak, true, threads)).map(|_| ()), Err(Cancelled));
        // asked to stop part of the way through, from another thread, as the editor's Cancel button does
        let progress = Progress::new();
        let watched = progress.clone();
        let canceller = std::thread::spawn(move || {
            while watched.fraction().unwrap_or(0.0) < 0.2 {
                std::thread::yield_now();
            }
            watched.cancel();
        });
        let stopped = run(&progress, || crate::spec::build_with(&oak, true, threads));
        canceller.join().unwrap();
        assert_eq!(stopped.map(|_| ()), Err(Cancelled), "the build ran to its end");
        // and what was left half done changes no later build
        assert_eq!(crate::spec::build_with(&oak, true, threads).unwrap().bricks, whole.bricks);
    }

    /// An oak 350 and 400 tall at the panel's usual spread, as the user
    /// built it (2026-11-19: "The progress bar keeps getting stuck when I
    /// set the OakTree to 350 to 400 height"). Each builds at single
    /// microbricks within a bound of processor time, with its bar moving
    /// all the way, and stops when asked part of the way through.
    ///
    /// Measured on 2026-11-19 (release, 16 threads): 1.0 to 1.4 seconds
    /// each, 190,000 to 250,000 bricks, 90 MB at the most; the bar's
    /// longest stand was 0.35 s, in the fitting. The window was what stood
    /// still, not the build: see `State::brick_tally` in the editor.
    ///
    /// Until 2026-11-21 this was marked ignore, as heavy, and held each
    /// build to 15 s and each stop to 1 s on the clock, which a machine
    /// busy with the other tests cannot promise. It is held now to what
    /// load does not change: the build's processor time (`par::meter`),
    /// and how far the bar went on after the stop was asked, which is the
    /// work done after it. Three builds, one seed at each height and one
    /// between, where it was six.
    #[test]
    fn a_tall_oak_builds_with_its_bar_moving_and_stops_when_asked() {
        use crate::spec::{try_build, Form, Spec};
        // (seconds of processor time on every thread, measured 2.5 to 3.4 in release on 2026-11-21, alone and three runs at once alike; two and a half times the most, as the other timing tests)
        const BOUND: f64 = 9.0;
        // (the bar after the stop was asked: each thread finishes the piece it holds and counts it, which was 0.13 of the bar at the most, at a tenth of the way, where the pieces are large; 0.05 at half and nothing at four fifths)
        const AFTER: f32 = 0.3;
        let (_, spread) = crate::tree::Tree::usual_size(crate::tree::Kind::Oak);
        let oak = |height: f64, seed: u64| Spec { form: Form::Tree, points: vec![crate::DVec3::splat(0.5)], radius: spread, rise: Some(height), tree: crate::tree::Tree { seed, ..crate::tree::Tree::of(crate::tree::Kind::Oak) }, ..Spec::default() };
        for (height, seed) in [(350.0, 1), (375.0, 2), (400.0, 3)] {
            let progress = Progress::new();
            let watched = progress.clone();
            let watcher = std::thread::spawn(move || {
                let mut seen = Vec::new();
                while watched.fraction() != Some(1.0) && !watched.cancelled() {
                    seen.extend(watched.fraction());
                    std::thread::sleep(std::time::Duration::from_millis(2));
                }
                seen
            });
            let spec = oak(height, seed);
            let (built, took) = crate::par::meter::processor_time(|| run(&progress, || try_build(&spec, true, crate::par::Threads::available())));
            // (a build that failed stops the watcher too)
            progress.cancel();
            let seen = watcher.join().unwrap();
            let built = built.unwrap().unwrap();
            println!("oak {height} seed {seed}: {} bricks, {took:?} of processor time, the bar seen at {} places", built.bricks.len(), seen.len());
            assert!(took.as_secs_f64() < BOUND, "oak {height} seed {seed}: {took:?} of processor time");
            assert!(built.grain == 1 && built.bricks.len() > 100_000, "oak {height} seed {seed}: {} bricks at {}", built.bricks.len(), built.grain);
            // the bar went through the middle on its way, and never back
            assert!(seen.windows(2).all(|pair| pair[0] <= pair[1]) && seen.iter().any(|f| *f > 0.3 && *f < 0.7), "oak {height} seed {seed}: {seen:?}");
        }
        // and stopped part of the way through, as Cancel does
        let tall = oak(400.0, 1);
        for at in [0.1, 0.5, 0.8] {
            let progress = Progress::new();
            let watched = progress.clone();
            let canceller = std::thread::spawn(move || {
                while watched.fraction().unwrap_or(0.0) < at {
                    std::thread::yield_now();
                }
                watched.cancel();
                watched.fraction().unwrap_or(0.0)
            });
            let stopped = run(&progress, || try_build(&tall, true, crate::par::Threads::available()));
            let asked = canceller.join().unwrap();
            let after = progress.fraction().unwrap_or(0.0) - asked;
            println!("asked to stop at {asked:.3}: the bar went on {after:.4}");
            assert_eq!(stopped.map(|_| ()), Err(Cancelled), "ran to its end past {at}");
            assert!(after < AFTER, "asked to stop at {asked:.3}, the bar went on {after:.3}");
        }
    }

    #[test]
    fn work_with_nothing_to_report_to_runs_as_it_would() {
        assert_eq!(part(0.2, 0.4, Stage::Fitting, || 7), 7);
        reached(1, 2);
        check();
    }
}
