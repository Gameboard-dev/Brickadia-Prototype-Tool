//! The jobs: one picture at a time on a worker thread, each with its
//! stage, its count of steps, a live ETA ([`crate::eta`]) and a cancel.
//! The model behind them is a [`Backend`]: stable-diffusion.cpp in the
//! program, a stand-in in the tests, so that the protocol and the life of
//! a job are tested with no model and no graphics card.

use crate::eta::{self, Progress, Stage, Times};
use std::collections::VecDeque;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Condvar, Mutex};
use std::time::Instant;

/// The longest prompt the service takes, in characters: the editor's 500
/// of the player's words inside its guidance (`full_prompt`), which adds
/// about 450.
pub const MOST_PROMPT: usize = 2000;

/// How many finished jobs are kept for the editor to fetch.
const KEPT: usize = 4;

/// A picture asked for.
#[derive(Clone, Debug, PartialEq)]
pub struct Request {
    pub prompt: String,
    pub seed: u32,
    pub width: u32,
    pub height: u32,
    /// for a picture extended: the old picture (RGB, its width and height)
    /// and the share of each side of the new one it fills, in the middle
    pub extend: Option<(Vec<u8>, u32, u32, [f64; 2])>,
}

impl Request {
    pub fn megapixels(&self) -> f64 {
        self.width as f64 * self.height as f64 / 1e6
    }
}

/// What the model reports as it goes: a stage and its count.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Event {
    pub stage: Stage,
    pub done: u64,
    pub of: u64,
}

/// Why a picture was not drawn, as the protocol's error codes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Failure {
    Cancelled,
    ModelsMissing,
    NotEnoughMemory,
    ModelFailed,
    /// a model file failed its check against the built-in list
    Refused,
    /// the computer's own memory was too short for the model's weights
    MemoryShort,
}

impl Failure {
    pub fn code(self) -> &'static str {
        match self {
            Failure::Cancelled => "cancelled",
            Failure::ModelsMissing => "models_missing",
            Failure::NotEnoughMemory => "not_enough_memory",
            Failure::ModelFailed => "model_failed",
            Failure::Refused => "files_refused",
            Failure::MemoryShort => "memory_short",
        }
    }
}

/// A picture drawn: width, height, RGB bytes from the top row.
pub struct Drawn {
    pub width: u32,
    pub height: u32,
    pub rgb: Vec<u8>,
}

/// The model: draws a picture, reporting each stage and step to `report`.
/// `cancel` is called from another thread while `draw` runs.
pub trait Backend: Send + Sync + 'static {
    fn draw(&self, request: &Request, report: &mut dyn FnMut(Event)) -> Result<Drawn, Failure>;
    fn cancel(&self);
    /// Whether the model is in memory, so that a picture need not read it
    /// from disk first (for the ETA's time before the first step).
    fn loaded(&self) -> bool {
        true
    }
    /// Where the weights are kept (`layout::Layout::code`), or "" for a
    /// model that has one way only: the times are kept for each.
    fn layout(&self) -> &'static str {
        ""
    }
    /// What memory is short, making pictures slower (`layout::Short::code`).
    fn short(&self) -> Option<&'static str> {
        None
    }
}

impl Failure {
    /// Whether a picture that failed so is tried once more: ERNIE-Image-Turbo
    /// failed 2 of 40 pictures in the bake-off ("diffusion output shape []
    /// does not match input") and drew both when asked again
    /// (brickloft-notes/gen99/bakeoff/timings.csv). A cancel, a refused
    /// file or a missing one would fail the same way again.
    pub fn retried(self) -> bool {
        matches!(self, Failure::ModelFailed | Failure::NotEnoughMemory | Failure::MemoryShort)
    }
}

/// A job's state as the protocol says it.
#[derive(Clone, Debug, PartialEq)]
pub enum State {
    Queued,
    Running,
    Done,
    Failed(&'static str),
    Cancelled,
}

impl State {
    pub fn name(&self) -> &'static str {
        match self {
            State::Queued | State::Running => "running",
            State::Done => "done",
            State::Failed(_) => "failed",
            State::Cancelled => "cancelled",
        }
    }
}

/// A job: its id, request, state, progress and, once done, its PNG.
pub struct Job {
    pub id: String,
    pub request: Request,
    pub state: State,
    pub stage: Stage,
    pub done: u64,
    pub of: u64,
    started: Instant,
    stage_started: Instant,
    /// when the sampling stage began and each step ended, for the ETA
    steps_taken: Vec<f64>,
    last_step: Option<Instant>,
    /// seconds before the first step, and the decode's, once known
    before: Option<f64>,
    sampling_ended: Option<Instant>,
    cancel: Arc<AtomicBool>,
    pub png: Option<Vec<u8>>,
    /// when the stages before the first step began, after any check
    pre_start: Option<Instant>,
    /// whether the model was in memory when the picture began
    loaded: bool,
    /// 1, or 2 when the picture is being tried again after a failure
    pub attempt: u32,
}

impl Job {
    fn new(id: String, request: Request) -> Job {
        let now = Instant::now();
        Job { id, request, state: State::Queued, stage: Stage::Load, done: 0, of: 1, started: now, stage_started: now, steps_taken: Vec::new(), last_step: None, before: None, sampling_ended: None, cancel: Arc::new(AtomicBool::new(false)), png: None, pre_start: None, loaded: true, attempt: 1 }
    }

    /// Where it has got, for the ETA.
    pub fn progress(&self, steps: u64) -> Progress {
        let elapsed = self.pre_start.map_or(0.0, |t| t.elapsed().as_secs_f64());
        Progress { stage: self.stage, done: self.done, of: self.of, elapsed, in_stage: self.stage_started.elapsed().as_secs_f64(), steps_taken: self.steps_taken.clone(), megapixels: self.request.megapixels(), steps, loaded: self.loaded }
    }

    /// Whether the model was set up and had drawn before this picture
    /// began, so that its load stage is only getting it ready, not reading
    /// it from disk (the editor names the stage so).
    pub fn warm(&self) -> bool {
        self.loaded
    }

    /// Back to the start, for the picture tried again.
    fn restart(&mut self, loaded: bool) {
        let now = Instant::now();
        (self.stage, self.done, self.of, self.started, self.stage_started) = (Stage::Load, 0, 1, now, now);
        (self.steps_taken, self.last_step, self.before, self.sampling_ended, self.pre_start, self.loaded) = (Vec::new(), None, None, None, None, loaded);
        self.attempt += 1;
    }

    fn note(&mut self, e: Event) {
        let now = Instant::now();
        if e.stage != Stage::Check && self.pre_start.is_none() {
            self.pre_start = Some(now);
        }
        let was_picture = self.stage == Stage::Picture;
        if e.stage != self.stage {
            if e.stage == Stage::Picture {
                self.before = self.pre_start.map(|t| (now - t).as_secs_f64());
                self.last_step = Some(now);
            }
            if was_picture {
                self.sampling_ended = Some(now);
            }
            self.stage = e.stage;
            self.stage_started = now;
        }
        // (a step timed only from the end of one before it: the first step's end, which enters the stage, starts the clock)
        if was_picture && e.stage == Stage::Picture && e.done > self.done {
            if let Some(last) = self.last_step {
                self.steps_taken.push((now - last).as_secs_f64());
            }
            self.last_step = Some(now);
        }
        self.done = e.done;
        self.of = e.of;
    }

    /// What this job measured, for the next estimate.
    fn measured(&self, ended: Instant) -> Times {
        let mp = self.request.megapixels().max(1e-6);
        // (the steps timed after the first's end: see `eta::step_seconds`)
        let step = if self.steps_taken.is_empty() { f64::NAN } else { self.steps_taken.iter().sum::<f64>() / self.steps_taken.len() as f64 };
        let decode = self.sampling_ended.map_or(f64::NAN, |s| (ended - s).as_secs_f64());
        let before = self.before.unwrap_or(f64::NAN);
        let (first, before) = if self.loaded { (f64::NAN, before) } else { (before, f64::NAN) };
        Times { first, before, step_per_mp: step / mp, decode_per_mp: decode / mp }
    }
}

/// Why a job was not taken.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Refusal {
    Busy,
}

struct Inner {
    jobs: VecDeque<Job>,
    /// the times measured for each layout, as read from the times files
    times: Vec<(&'static str, Times)>,
    /// when the last job ended (or the service began), for the idle exit
    idle_since: Instant,
}

/// The jobs and the worker that runs them.
pub struct Jobs<B: Backend> {
    backend: Arc<B>,
    inner: Mutex<Inner>,
    wake: Condvar,
    /// the sampling steps of every picture
    pub steps: u64,
    /// the times last kept for a layout, or the prior for it
    read_times: Box<dyn Fn(&str) -> Times + Send + Sync>,
    /// called with a layout's new times after each picture, to keep them
    keep_times: Box<dyn Fn(&str, Times) + Send + Sync>,
}

/// How the times of a layout are read and kept (the generator's files).
pub struct TimesStore {
    pub read: Box<dyn Fn(&str) -> Times + Send + Sync>,
    pub keep: Box<dyn Fn(&str, Times) + Send + Sync>,
}

impl TimesStore {
    /// The same times for every layout, kept nowhere: for the tests.
    pub fn fixed(times: Times) -> TimesStore {
        TimesStore { read: Box::new(move |_| times), keep: Box::new(|_, _| {}) }
    }
}

impl<B: Backend> Jobs<B> {
    pub fn new(backend: B, store: TimesStore, steps: u64) -> Arc<Jobs<B>> {
        let jobs = Arc::new(Jobs { backend: Arc::new(backend), inner: Mutex::new(Inner { jobs: VecDeque::new(), times: Vec::new(), idle_since: Instant::now() }), wake: Condvar::new(), steps, read_times: store.read, keep_times: store.keep });
        let worker = jobs.clone();
        std::thread::Builder::new().name("worker".into()).spawn(move || worker.work()).expect("the worker thread");
        jobs
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, Inner> {
        self.inner.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// The model, for its state.
    pub fn backend(&self) -> &B {
        &self.backend
    }

    /// The times for the layout the model is in now: those measured in it
    /// on this computer before (kept in a file, so that a picture's first
    /// estimate is right, not the prior's), else the prior.
    fn times(&self, inner: &mut Inner) -> Times {
        let layout = self.backend.layout();
        if let Some((_, t)) = inner.times.iter().find(|(l, _)| *l == layout) {
            return *t;
        }
        let t = (self.read_times)(layout);
        inner.times.push((layout, t));
        t
    }

    /// About how long a picture of `megapixels` takes with the model in
    /// memory, seconds, in the layout it is in (or would be first set up in).
    pub fn seconds(&self, megapixels: f64) -> f64 {
        let t = self.times(&mut self.lock());
        // (`before` runs to the end of the first step: see `eta::left`)
        t.before + (self.steps - 1) as f64 * t.step_per_mp * megapixels + t.decode_per_mp * megapixels
    }

    /// Take a request as a new job, or refuse it while another runs.
    pub fn submit(&self, request: Request) -> Result<String, Refusal> {
        let mut inner = self.lock();
        if inner.jobs.iter().any(|j| matches!(j.state, State::Queued | State::Running)) {
            return Err(Refusal::Busy);
        }
        let id = crate::token::hex(16);
        inner.jobs.push_back(Job::new(id.clone(), request));
        while inner.jobs.len() > KEPT {
            inner.jobs.pop_front();
        }
        self.wake.notify_all();
        Ok(id)
    }

    /// Ask job `id` to stop; `false` if there is no such job.
    pub fn cancel(&self, id: &str) -> bool {
        let mut inner = self.lock();
        let Some(job) = inner.jobs.iter_mut().find(|j| j.id == id) else { return false };
        job.cancel.store(true, Ordering::Relaxed);
        match job.state {
            State::Queued => job.state = State::Cancelled,
            State::Running => self.backend.cancel(),
            _ => {}
        }
        true
    }

    /// `f` of job `id`, with the seconds it has left, if there is one.
    pub fn with<T>(&self, id: &str, f: impl FnOnce(&Job, f64) -> T) -> Option<T> {
        let mut inner = self.lock();
        let times = self.times(&mut inner);
        let job = inner.jobs.iter().find(|j| j.id == id)?;
        let left = match job.state {
            State::Queued | State::Running => eta::left(&job.progress(self.steps), times),
            _ => 0.0,
        };
        Some(f(job, left))
    }

    /// Whether a job is waiting or running.
    pub fn busy(&self) -> bool {
        self.lock().jobs.iter().any(|j| matches!(j.state, State::Queued | State::Running))
    }

    /// Seconds since the last job ended, or 0 while one runs.
    pub fn idle(&self) -> f64 {
        let inner = self.lock();
        if inner.jobs.iter().any(|j| matches!(j.state, State::Queued | State::Running)) { 0.0 } else { inner.idle_since.elapsed().as_secs_f64() }
    }

    /// The worker: wait for a job, draw it, keep the result.
    fn work(&self) {
        loop {
            let (id, request, cancel) = {
                let mut inner = self.lock();
                loop {
                    if let Some(job) = inner.jobs.iter_mut().find(|j| j.state == State::Queued) {
                        job.state = State::Running;
                        job.restart(self.backend.loaded());
                        job.attempt = 1;
                        break (job.id.clone(), job.request.clone(), job.cancel.clone());
                    }
                    inner = self.wake.wait(inner).unwrap_or_else(|e| e.into_inner());
                }
            };
            let mut report = |e: Event| {
                if let Some(job) = self.lock().jobs.iter_mut().find(|j| j.id == id) {
                    job.note(e);
                }
            };
            let mut drawn = if cancel.load(Ordering::Relaxed) { Err(Failure::Cancelled) } else { self.backend.draw(&request, &mut report) };
            // (once more after a failure that may not recur, from the start, the bar too)
            if let Err(f) = drawn {
                if f.retried() && !cancel.load(Ordering::Relaxed) {
                    crate::engine::log::line("warning", &format!("the picture failed ({}); trying it once more", f.code()));
                    if let Some(job) = self.lock().jobs.iter_mut().find(|j| j.id == id) {
                        job.restart(self.backend.loaded());
                    }
                    drawn = self.backend.draw(&request, &mut report);
                }
            }
            let png = drawn.and_then(|d| crate::picture::png(&d).map_err(|_| Failure::ModelFailed));
            let ended = Instant::now();
            let mut inner = self.lock();
            let mut learnt = None;
            if let Some(job) = inner.jobs.iter_mut().find(|j| j.id == id) {
                job.state = match png {
                    Ok(png) => {
                        job.png = Some(png);
                        learnt = Some(job.measured(ended));
                        State::Done
                    }
                    Err(_) if cancel.load(Ordering::Relaxed) => State::Cancelled,
                    Err(Failure::Cancelled) => State::Cancelled,
                    Err(f) => State::Failed(f.code()),
                };
            }
            if let Some(m) = learnt {
                let layout = self.backend.layout();
                let t = self.times(&mut inner).learn(m);
                if let Some(slot) = inner.times.iter_mut().find(|(l, _)| *l == layout) {
                    slot.1 = t;
                }
                (self.keep_times)(layout, t);
            }
            inner.idle_since = Instant::now();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn steps_are_timed_from_the_first_steps_end_and_the_stages_before_from_after_the_check() {
        let mut job = Job::new("a".into(), Request { prompt: "a rose".into(), seed: 1, width: 1024, height: 1024, extend: None });
        job.loaded = false;
        let e = |stage, done, of| Event { stage, done, of };
        job.note(e(Stage::Check, 0, 100));
        assert!(job.pre_start.is_none(), "the check is not part of the time before the first step");
        job.note(e(Stage::Load, 0, 1));
        assert!(job.pre_start.is_some());
        std::thread::sleep(std::time::Duration::from_millis(20));
        // (the first step's end enters the stage: no step timed yet, as its time is the load's too)
        job.note(e(Stage::Picture, 1, 8));
        assert!(job.steps_taken.is_empty());
        assert!(job.before.is_some_and(|b| b >= 0.02));
        std::thread::sleep(std::time::Duration::from_millis(10));
        job.note(e(Stage::Picture, 2, 8));
        assert_eq!(job.steps_taken.len(), 1);
        assert!(job.steps_taken[0] >= 0.01 && job.steps_taken[0] < 1.0);
        // (measured as a first picture's: the time before goes to `first`)
        let m = job.measured(Instant::now());
        assert!(m.first.is_finite() && m.before.is_nan());
    }
}
