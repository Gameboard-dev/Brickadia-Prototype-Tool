//! The forms set down without bricks (a landscape's plants) built behind
//! the window, many at once (see [`State::build_owed`]).
//!
//! A landscape's plants were built one at a time, each with every core
//! (`brickloft_core::par`), at about 27,000 bricks a second: 87 s for the
//! 788 plants of a 1000 by 800 Mediterranean lawn (docs/performance.md,
//! "Randomize on a large lawn"). Most plants are small, and a small build
//! shares little out: its blocks of cells are too few to be worth a
//! thread, and what is shared out waits for its slowest piece. So each
//! plant is built here on a thread of its own, one thread a core, and a
//! plant's own build shares its work out only once fewer plants are left
//! than there are cores. A plant is the same bricks on any number of
//! threads (`brickloft_core::par`'s rules, and its tests), so this is
//! the same bricks as one at a time.
//!
//! The threads are started for one Randomize and end when its plants are
//! built or the work is cancelled; a pool kept between Randomizes would
//! save their starting, a tenth of a millisecond each, on work of seconds.
//! They run below the window's own priority, so that the frame loop is
//! given a core when it asks for one while every core is building.

use super::*;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::mpsc::{Receiver, TryRecvError};
use std::sync::Mutex;

/// What one build sends back: which form of the list it is, and its bricks
/// or why there are none, with them drawn apart (see [`Part::drawn_apart`]).
type Answer = (usize, Result<(Built, Part), BuildError>);

/// The builds of forms set down without bricks, under way on threads of
/// their own. Dropped, they stop: a build under way stops at its next
/// look at its progress, and none not yet begun is begun.
pub(super) struct Owed {
    /// each form being built, as the workspace holds it: what tells which
    /// forms an answer is for
    asked: Vec<Spec>,
    answers: Receiver<Answer>,
    /// how many answers have been given to the workspace
    answered: usize,
    /// answers come and not yet given, held while a join is put together
    /// (see [`Owed::arrived`])
    held: Vec<Answer>,
    /// whether every thread has ended
    gone: bool,
    /// when answers were last given to the workspace, or the builds begun
    pub(super) settled_ms: f64,
    /// each thread's build under way, for the bar and to stop it
    running: Arc<Mutex<Vec<Option<Arc<Progress>>>>>,
    stop: Arc<AtomicBool>,
}

impl Owed {
    /// Begin building `forms`, each as the workspace holds it and as it is
    /// to be built, with its paint, in the order given.
    pub(super) fn start(forms: Vec<(Spec, Spec, Paint)>) -> Owed {
        let (asked, fitted): (Vec<Spec>, Vec<(Spec, Spec, Paint)>) = forms.into_iter().map(|form| (form.0.clone(), form)).unzip();
        let cores = brickloft_core::par::Threads::available().count();
        let threads = cores.min(fitted.len()).max(1);
        let (send, answers) = std::sync::mpsc::channel();
        let running = Arc::new(Mutex::new(vec![None; threads]));
        let stop = Arc::new(AtomicBool::new(false));
        let (fitted, next) = (Arc::new(fitted), Arc::new(AtomicUsize::new(0)));
        for me in 0..threads {
            let (fitted, next, send, running, stop) = (fitted.clone(), next.clone(), send.clone(), running.clone(), stop.clone());
            std::thread::spawn(move || {
                below_the_window();
                loop {
                    // (`Relaxed`: each number is handed out once whatever the ordering, as in `par`)
                    let k = next.fetch_add(1, Ordering::Relaxed);
                    if k >= fitted.len() || stop.load(Ordering::Relaxed) {
                        return;
                    }
                    // Each on one thread while there are at least as many
                    // left as cores; the last few share the cores out
                    // between them.
                    let left = fitted.len() - k;
                    let share = brickloft_core::par::Threads::at_most(cores / left.min(cores));
                    let progress = Progress::new();
                    if let Ok(mut running) = running.lock() {
                        running[me] = Some(progress.clone());
                    }
                    // (stopped between the lock above and here: this build is stopped at once)
                    if stop.load(Ordering::Relaxed) {
                        return;
                    }
                    // A build that panics is a form with no bricks, as one
                    // that fails is, and not a thread gone with its answer
                    // never sent, which would leave the bar waiting.
                    let (asked, spec, paint) = &fitted[k];
                    // (and drawn apart here, as it is drawn while the join of its wave is put together: see `State::stand_in`)
                    let drawn = |built: Built| {
                        let part = Part::drawn_apart((&built, paint, bounds_of(&built), [0; 3], asked), Some(false));
                        (built, part)
                    };
                    let built = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| brickloft_core::progress::run(&progress, || brickloft_core::spec::try_build(spec, true, share).map(drawn))));
                    if let Ok(mut running) = running.lock() {
                        running[me] = None;
                    }
                    let answer = match built {
                        Ok(Ok(result)) => result,
                        // (cancelled: nobody waits for it)
                        Ok(Err(_)) => return,
                        Err(_) => Err(BuildError::from("its build came to grief")),
                    };
                    if send.send((k, answer)).is_err() {
                        return;
                    }
                }
            });
        }
        Owed { asked, answers, answered: 0, held: Vec::new(), gone: false, settled_ms: crate::now_ms(), running, stop }
    }

    /// The answers that have come since the last look and those held
    /// since, each with the form it is for as the workspace holds it; or,
    /// unless `settle`, none, and those come are held for a later look,
    /// but for the last answers, which are given at once.
    ///
    /// Held so that plants arriving one or two a frame are given to the
    /// workspace together (see `State::build_owed`): each change to a
    /// landscape's plants puts its lawn and every plant together again,
    /// as one join, on a thread of its own, and a change while one was
    /// under way stopped it and began another.
    pub(super) fn arrived(&mut self, settle: bool) -> Vec<(&Spec, Result<(Built, Part), BuildError>)> {
        loop {
            match self.answers.try_recv() {
                Ok(answer) => self.held.push(answer),
                // (every thread gone with answers missing cannot happen, since a thread that panics answers: but were it to, the forms left are begun again, see `build_owed`)
                Err(TryRecvError::Disconnected) => {
                    self.gone = true;
                    break;
                }
                Err(TryRecvError::Empty) => break,
            }
        }
        // (nothing held: nothing to wait for, and every thread gone with nothing held is every answer given;
        // and the last come: the join under way would be begun again for them anyway, and the finished picture waited a join longer)
        let last = self.gone || self.answered + self.held.len() >= self.asked.len();
        if !settle && !last && !self.held.is_empty() {
            return Vec::new();
        }
        let come = std::mem::take(&mut self.held);
        if !come.is_empty() {
            self.settled_ms = crate::now_ms();
        }
        self.answered = if self.gone { self.asked.len() } else { self.answered + come.len() };
        come.into_iter().map(|(k, result)| (&self.asked[k], result)).collect()
    }

    /// How many answers are held (see [`Owed::arrived`]).
    pub(super) fn held(&self) -> usize {
        self.held.len()
    }

    /// Wait for the next answer, for at most `longest`.
    pub(super) fn next(&mut self, longest: std::time::Duration) -> Option<(&Spec, Result<(Built, Part), BuildError>)> {
        match self.answers.recv_timeout(longest) {
            Ok((k, result)) => {
                self.answered += 1;
                Some((&self.asked[k], result))
            }
            Err(std::sync::mpsc::RecvTimeoutError::Disconnected) => {
                self.answered = self.asked.len();
                None
            }
            Err(std::sync::mpsc::RecvTimeoutError::Timeout) => None,
        }
    }

    /// Whether every form has been answered for.
    pub(super) fn finished(&self) -> bool {
        self.answered >= self.asked.len()
    }

    /// How many forms are still to be answered for.
    pub(super) fn unanswered(&self) -> usize {
        self.asked.len() - self.answered.min(self.asked.len())
    }

    /// How far the builds under way have got between them, in forms.
    pub(super) fn under_way(&self) -> f64 {
        self.running.lock().map_or(0.0, |running| running.iter().flatten().map(|p| p.fraction().unwrap_or(0.0) as f64).sum())
    }

    /// Stop every build: those under way at their next look at their
    /// progress, and those not begun.
    pub(super) fn cancel(&self) {
        self.stop.store(true, Ordering::Relaxed);
        if let Ok(running) = self.running.lock() {
            running.iter().flatten().for_each(|p| p.cancel());
        }
    }
}

impl Drop for Owed {
    fn drop(&mut self) {
        self.cancel();
    }
}

/// Put the thread this is called on below the window's priority, where
/// the system allows: a build behind the window then waits for the frame
/// loop and not the other way about, with every core building. On Windows,
/// `SetThreadPriority` with `THREAD_PRIORITY_BELOW_NORMAL`, from kernel32,
/// which the program links already:
/// <https://learn.microsoft.com/en-us/windows/win32/api/processthreadsapi/nf-processthreadsapi-setthreadpriority>
/// Elsewhere it is left as it is.
fn below_the_window() {
    #[cfg(windows)]
    {
        #[link(name = "kernel32")]
        extern "system" {
            fn GetCurrentThread() -> *mut std::ffi::c_void;
            fn SetThreadPriority(thread: *mut std::ffi::c_void, priority: i32) -> i32;
        }
        const THREAD_PRIORITY_BELOW_NORMAL: i32 = -1;
        // SAFETY: the pseudo-handle of the calling thread, always valid, and a documented priority
        unsafe {
            SetThreadPriority(GetCurrentThread(), THREAD_PRIORITY_BELOW_NORMAL);
        }
    }
}
